//! Reactive state with `Copy` arena handles (decision D0010).
//!
//! All state lives in a runtime that belongs to the UI thread. A
//! [`Signal`] is a slot number and a generation. Reading a signal while a
//! component builds subscribes that component, and changing it marks the
//! subscribers to be built again.
//!
//! The runtime is borrowed only while it is changed, never while user code
//! runs, so code inside [`Signal::map`] or [`Signal::update`] may use other
//! signals.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

/// Identifies one component instance. An identity is never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentId(u64);

/// Why a signal could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StateError {
  /// The component that owned the state has been removed.
  Disposed,
  /// The state is being changed by code that is still running, for example
  /// a signal read inside its own [`Signal::update`].
  InUse,
}

impl fmt::Display for StateError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      StateError::Disposed => {
        f.write_str("this state belonged to a component that has been removed")
      },
      StateError::InUse => f.write_str(
        "this state is already being changed; it cannot be used inside its own update",
      ),
    }
  }
}

impl std::error::Error for StateError {}

struct Slot {
  generation: u32,
  value: Option<Rc<dyn Any>>,
  subscribers: BTreeSet<ComponentId>,
}

#[derive(Default)]
struct ScopeData {
  owned: Vec<u32>,
  reads: BTreeSet<u32>,
}

#[derive(Default)]
struct Runtime {
  slots: Vec<Slot>,
  free: Vec<u32>,
  scopes: HashMap<ComponentId, ScopeData>,
  next_id: u64,
  current: Option<ComponentId>,
  dirty: BTreeSet<ComponentId>,
}

thread_local! {
  static RT: RefCell<Runtime> = RefCell::new(Runtime::default());
  static ON_CHANGE: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
  static OWNER: Cell<Option<ComponentId>> = const { Cell::new(None) };
}

/// The component that code running now belongs to, if any (D0046).
///
/// While a component builds, it is that component. While a [`Callback`]
/// runs, it is the component that was its owner when it was made, so an
/// event handler belongs to the component whose code wrote it. Timers and
/// tasks started now belong to this component, and end when it is
/// removed. Outside both, there is no owner.
///
/// [`Callback`]: crate::Callback
///
/// ```
/// use dovetail_core::{BuildContext, Callback, Component, Tree, View, owner};
///
/// struct Panel;
///
/// impl Component for Panel {
///   type Props = Callback<()>;
///
///   fn build(check: &Callback<()>, cx: &mut BuildContext<'_>) -> View {
///     assert_eq!(owner(), Some(cx.id()));
///     check.call(());
///     View::Empty
///   }
/// }
///
/// assert_eq!(owner(), None);
/// let mut tree = Tree::new();
/// // Made outside any component, so it runs with no owner.
/// tree.mount(View::component::<Panel>(Callback::new(|()| {
///   assert_eq!(owner(), None);
/// })));
/// ```
pub fn owner() -> Option<ComponentId> {
  OWNER.get()
}

/// A handler and the component that was the [`owner`] when it was made,
/// kept together behind one pointer, so a handler that keeps its owner is
/// no bigger than one that does not. Used by [`Callback`] and the element
/// handlers.
///
/// [`Callback`]: crate::Callback
pub(crate) struct Owned<F: ?Sized> {
  pub(crate) owner: Option<ComponentId>,
  pub(crate) run: F,
}

impl<F> Owned<F> {
  /// `run`, owned by the component that is the owner now.
  pub(crate) fn new(run: F) -> Self {
    Owned { owner: owner(), run }
  }
}

impl<F: ?Sized> Owned<F> {
  /// Runs `call` with the handler, as its owner.
  pub(crate) fn with<R>(
    &self,
    call: impl FnOnce(&F) -> R,
  ) -> R {
    with_owner(self.owner, || call(&self.run))
  }
}

/// Runs `run` as if it belonged to `owner`, or to no component with
/// `None`, then puts the owner back, even if `run` panics (D0046).
///
/// Work that must go on after the component that starts it is removed,
/// such as saving a file, starts its timers and tasks with
/// `with_owner(None, ..)`. An object that outlives the component using it
/// keeps [`owner()`] from when it was made, and starts its work under that.
///
/// ```
/// use dovetail_core::{ComponentId, owner, with_owner};
///
/// let kept: Option<ComponentId> = owner();
/// let seen = with_owner(None, owner);
/// assert_eq!(seen, None);
/// assert_eq!(owner(), kept);
/// ```
pub fn with_owner<R>(
  owner: Option<ComponentId>,
  run: impl FnOnce() -> R,
) -> R {
  struct Restore(Option<ComponentId>);
  impl Drop for Restore {
    fn drop(&mut self) {
      OWNER.set(self.0);
    }
  }
  let _restore = Restore(OWNER.replace(owner));
  run()
}

/// Sets what happens when a state change marks a component, on this
/// thread. A window uses it to ask for a redraw, so `Tree::update` runs.
/// `None` removes the hook.
pub fn set_on_change(hook: Option<Rc<dyn Fn()>>) {
  ON_CHANGE.with_borrow_mut(|h| *h = hook);
}

/// Runs the state-change hook, so windows redraw. Also used by requests
/// that are not state, such as moving focus.
/// The component that is building, as the reactive runtime sees it.
pub(crate) fn current() -> Option<ComponentId> {
  RT.with_borrow(|rt| rt.current)
}

/// Marks components to be built again, and tells the windows.
pub(crate) fn mark(ids: impl IntoIterator<Item = ComponentId>) {
  let before = RT.with_borrow(|rt| rt.dirty.len());
  let after = RT.with_borrow_mut(|rt| {
    rt.dirty.extend(ids);
    rt.dirty.len()
  });
  if after != before {
    notify_change();
  }
}

pub(crate) fn notify_change() {
  ON_CHANGE.with_borrow(|hook| {
    if let Some(hook) = hook {
      hook();
    }
  });
}

/// Counts of what the runtime holds on this thread. Used to check that
/// nothing is left behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeStats {
  /// Component instances that own state.
  pub components: usize,
  /// State values that are alive.
  pub values: usize,
  /// Subscriptions from components to state.
  pub subscriptions: usize,
}

/// What the runtime holds on this thread.
pub fn runtime_stats() -> RuntimeStats {
  RT.with_borrow(|rt| RuntimeStats {
    components: rt.scopes.len(),
    values: rt
      .slots
      .iter()
      .filter(|s| s.value.is_some())
      .count(),
    subscriptions: rt.slots.iter().map(|s| s.subscribers.len()).sum(),
  })
}

pub(crate) fn new_component() -> ComponentId {
  RT.with_borrow_mut(|rt| {
    rt.next_id += 1;
    let id = ComponentId(rt.next_id);
    rt.scopes.insert(id, ScopeData::default());
    id
  })
}

/// Runs `build` as component `id`. Its earlier reads are forgotten first,
/// so it subscribes only to what this build reads.
pub(crate) fn building<R>(
  id: ComponentId,
  build: impl FnOnce() -> R,
) -> R {
  let previous = RT.with_borrow_mut(|rt| {
    let rt = &mut *rt;
    let reads = rt
      .scopes
      .get_mut(&id)
      .map(|s| std::mem::take(&mut s.reads))
      .unwrap_or_default();
    for index in reads {
      rt.slots[index as usize].subscribers.remove(&id);
    }
    rt.current.replace(id)
  });
  // Restore the previous component even if `build` panics.
  struct Restore(Option<ComponentId>);
  impl Drop for Restore {
    fn drop(&mut self) {
      let previous = self.0;
      RT.with_borrow_mut(|rt| rt.current = previous);
    }
  }
  let _restore = Restore(previous);
  // The build, and what it starts, belong to this component (D0046).
  with_owner(Some(id), build)
}

/// Removes component `id`, its state and its subscriptions, and ends its
/// timers and tasks. Values are dropped after the runtime is released, so
/// their `Drop` may use it.
pub(crate) fn dispose(id: ComponentId) {
  let dropped: Vec<Rc<dyn Any>> = RT.with_borrow_mut(|rt| {
    let rt = &mut *rt;
    let mut dropped = Vec::new();
    if let Some(data) = rt.scopes.remove(&id) {
      for index in data.reads {
        rt.slots[index as usize].subscribers.remove(&id);
      }
      for index in data.owned {
        let slot = &mut rt.slots[index as usize];
        slot.generation = slot.generation.wrapping_add(1);
        for subscriber in std::mem::take(&mut slot.subscribers) {
          if let Some(s) = rt.scopes.get_mut(&subscriber) {
            s.reads.remove(&index);
          }
        }
        dropped.extend(slot.value.take());
        rt.free.push(index);
      }
    }
    rt.dirty.remove(&id);
    dropped
  });
  drop(dropped);
  // Its timers and tasks end with it, so no late callback finds its state
  // gone (D0046).
  crate::task::end_owned_by(id);
}

/// The components marked since the last call, in creation order.
#[cfg(test)]
pub(crate) fn take_dirty() -> BTreeSet<ComponentId> {
  RT.with_borrow_mut(|rt| std::mem::take(&mut rt.dirty))
}

/// True when a component for which `mine` is true is marked (M16).
pub(crate) fn any_dirty_where(mine: impl Fn(ComponentId) -> bool) -> bool {
  RT.with_borrow(|rt| rt.dirty.iter().any(|&id| mine(id)))
}

/// Takes the marked components for which `mine` is true, in creation
/// order, and leaves the others marked for the trees that hold them.
pub(crate) fn take_dirty_where(
  mine: impl Fn(ComponentId) -> bool
) -> BTreeSet<ComponentId> {
  RT.with_borrow_mut(|rt| {
    let (taken, left) = std::mem::take(&mut rt.dirty)
      .into_iter()
      .partition(|&id| mine(id));
    rt.dirty = left;
    taken
  })
}

/// A handle to a piece of reactive state. It is `Copy` whatever `T` is, so
/// closures can capture it with `move` and it can still be used afterwards.
///
/// ```
/// use dovetail_core::{BuildContext, Component, Tree, View};
///
/// struct Counter;
///
/// impl Component for Counter {
///   type Props = ();
///
///   fn build(_: &(), cx: &mut BuildContext<'_>) -> View {
///     let count = cx.use_state(|| 0);
///     let on_click = move |_: ()| count.update(|value| *value += 1);
///     let text = count.map(|value| format!("Count: {value}"));
///     let _ = on_click;
///     View::text(text)
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<Counter>(()));
/// assert_eq!(tree.output(tree.root().unwrap()), Some(&View::text("Count: 0")));
/// ```
pub struct Signal<T> {
  index: u32,
  generation: u32,
  _type: PhantomData<fn() -> T>,
}

impl<T> Clone for Signal<T> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for Signal<T> {}

impl<T> PartialEq for Signal<T> {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.index == other.index && self.generation == other.generation
  }
}

impl<T> Eq for Signal<T> {}

impl<T> fmt::Debug for Signal<T> {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "Signal({}#{})", self.index, self.generation)
  }
}

/// Makes state owned by the component that is building. Most code uses
/// [`BuildContext::use_state`](crate::BuildContext::use_state) instead, which
/// keeps the same state between builds.
///
/// An object that keeps its state in a signal makes it here, and is itself
/// made once with `use_state`:
///
/// ```
/// use dovetail_core::{BuildContext, Component, Signal, Tree, View, create_signal};
/// use std::cell::Cell;
///
/// #[derive(Clone, Copy, PartialEq)]
/// struct Clicks(Signal<u32>);
///
/// impl Clicks {
///   fn new() -> Self {
///     Clicks(create_signal(0))
///   }
///
///   fn add(self) {
///     self.0.update(|n| *n += 1);
///   }
/// }
///
/// thread_local! {
///   static KEPT: Cell<Option<Clicks>> = const { Cell::new(None) };
/// }
///
/// struct App;
///
/// impl Component for App {
///   type Props = ();
///
///   fn build(_: &(), cx: &mut BuildContext<'_>) -> View {
///     let clicks = cx.use_state(Clicks::new).get();
///     KEPT.set(Some(clicks));
///     View::text(format!("{} clicks", clicks.0.get()))
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<App>(()));
/// KEPT.get().unwrap().add();
/// tree.update();
/// assert_eq!(tree.output(tree.root().unwrap()), Some(&View::text("1 clicks")));
/// ```
///
/// # Panics
///
/// If no component is building.
pub fn create_signal<T: 'static>(value: T) -> Signal<T> {
  let building = RT.with_borrow(|rt| rt.current.is_some());
  assert!(building, "state can only be made while a component builds");
  create_signal_anywhere(value)
}

/// Makes state owned by the component that is building, or, while none
/// builds, by no component, so it lasts until the thread ends. Only for
/// framework objects made once, such as `Settings` (D0050).
pub(crate) fn create_signal_anywhere<T: 'static>(value: T) -> Signal<T> {
  let value: Rc<dyn Any> = Rc::new(RefCell::new(value));
  RT.with_borrow_mut(|rt| {
    let owner = rt.current;
    let index = match rt.free.pop() {
      Some(index) => {
        rt.slots[index as usize].value = Some(value);
        index
      },
      None => {
        rt.slots.push(Slot {
          generation: 0,
          value: Some(value),
          subscribers: BTreeSet::new(),
        });
        u32::try_from(rt.slots.len() - 1).expect("too many state values")
      },
    };
    if let Some(owner) = owner {
      rt.scopes
        .get_mut(&owner)
        .expect("building component")
        .owned
        .push(index);
    }
    Signal {
      index,
      generation: rt.slots[index as usize].generation,
      _type: PhantomData,
    }
  })
}

impl<T: 'static> Signal<T> {
  /// The value's cell, after checking the handle. When `subscribe` is
  /// true and a component is building, that component subscribes.
  fn cell(
    self,
    subscribe: bool,
  ) -> Result<(Rc<RefCell<T>>, BTreeSet<ComponentId>), StateError> {
    RT.with_borrow_mut(|rt| {
      let rt = &mut *rt;
      let slot = rt
        .slots
        .get_mut(self.index as usize)
        .ok_or(StateError::Disposed)?;
      if slot.generation != self.generation {
        return Err(StateError::Disposed);
      }
      let value = slot.value.clone().ok_or(StateError::Disposed)?;
      if subscribe && let Some(current) = rt.current {
        slot.subscribers.insert(current);
        if let Some(scope) = rt.scopes.get_mut(&current) {
          scope.reads.insert(self.index);
        }
      }
      let subscribers = if subscribe {
        BTreeSet::new()
      } else {
        slot.subscribers.clone()
      };
      let cell = value
        .downcast::<RefCell<T>>()
        .unwrap_or_else(|_| unreachable!("type is fixed by the handle"));
      Ok((cell, subscribers))
    })
  }

  /// Reads the value. While a component builds, the read subscribes it.
  ///
  /// # Errors
  ///
  /// [`StateError::Disposed`] when the component that owned the state has been
  /// removed, and [`StateError::InUse`] when the value is being changed.
  pub fn try_map<R>(
    self,
    read: impl FnOnce(&T) -> R,
  ) -> Result<R, StateError> {
    let (cell, _) = self.cell(true)?;
    let value = cell.try_borrow().map_err(|_| StateError::InUse)?;
    Ok(read(&value))
  }

  /// Reads the value and makes something from it, as in `count.map(...)`.
  ///
  /// # Panics
  ///
  /// With a clear message, if [`Signal::try_map`] fails.
  pub fn map<R>(
    self,
    read: impl FnOnce(&T) -> R,
  ) -> R {
    self
      .try_map(read)
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// A copy of the value, without making the component that builds a
  /// reader. Core's own objects, such as `Settings`, keep their readers
  /// themselves.
  ///
  /// # Panics
  ///
  /// As [`Signal::map`].
  pub(crate) fn get_untracked(self) -> T
  where
    T: Clone,
  {
    let (cell, _) = self.cell(false).unwrap_or_else(|e| panic!("{e}"));
    let value = cell
      .try_borrow()
      .unwrap_or_else(|_| panic!("{}", StateError::InUse));
    value.clone()
  }

  /// A copy of the value.
  ///
  /// # Panics
  ///
  /// As [`Signal::map`].
  pub fn get(self) -> T
  where
    T: Clone,
  {
    self.map(T::clone)
  }

  /// Changes the value and marks every component that read it.
  ///
  /// # Errors
  ///
  /// [`StateError::Disposed`] when the component that owned the state has been
  /// removed, and [`StateError::InUse`] when the value is being read or
  /// changed.
  pub fn try_update(
    self,
    change: impl FnOnce(&mut T),
  ) -> Result<(), StateError> {
    let (cell, subscribers) = self.cell(false)?;
    {
      let mut value = cell
        .try_borrow_mut()
        .map_err(|_| StateError::InUse)?;
      change(&mut value);
    }
    let marked = !subscribers.is_empty();
    RT.with_borrow_mut(|rt| rt.dirty.extend(subscribers));
    if marked {
      // Called with no borrow held, so the hook may use the runtime.
      notify_change();
    }
    Ok(())
  }

  /// Changes the value, as in `count.update(|value| *value += 1)`.
  ///
  /// When the component that owned the state has been removed, the change
  /// has nowhere to go. It is dropped, and a warning with the part `state`
  /// names the file and line of the call (D0046). Timers and tasks end with
  /// their component, so their callbacks never meet this; code that keeps
  /// a handle some other way may, and can use [`Signal::try_update`] to
  /// know.
  ///
  /// ```
  /// use dovetail_core::{BuildContext, Component, Signal, Tree, View};
  /// use std::cell::Cell;
  ///
  /// thread_local! {
  ///   static KEPT: Cell<Option<Signal<u32>>> = const { Cell::new(None) };
  /// }
  ///
  /// struct Counter;
  ///
  /// impl Component for Counter {
  ///   type Props = ();
  ///
  ///   fn build(_: &(), cx: &mut BuildContext<'_>) -> View {
  ///     KEPT.set(Some(cx.use_state(|| 0)));
  ///     View::Empty
  ///   }
  /// }
  ///
  /// let mut tree = Tree::new();
  /// tree.mount(View::component::<Counter>(()));
  /// let count = KEPT.get().unwrap();
  /// count.update(|n| *n += 1);
  /// tree.unmount();
  /// // Logged as a warning and dropped: the counter has gone.
  /// count.update(|n| *n += 1);
  /// ```
  ///
  /// # Panics
  ///
  /// With a clear message when the value is being read or changed by code
  /// that is still running ([`StateError::InUse`]).
  #[track_caller]
  pub fn update(
    self,
    change: impl FnOnce(&mut T),
  ) {
    match self.try_update(change) {
      Ok(()) => {},
      Err(StateError::Disposed) => {
        let at = std::panic::Location::caller();
        crate::warning!(
          "state",
          "a change at {}:{} was dropped: {}",
          at.file(),
          at.line(),
          StateError::Disposed
        );
      },
      Err(e) => panic!("{e}"),
    }
  }

  /// Replaces the value. When the component that owned the state has been
  /// removed, the value is dropped and a warning logged, as
  /// [`Signal::update`] says.
  ///
  /// # Panics
  ///
  /// As [`Signal::update`].
  #[track_caller]
  pub fn set(
    self,
    value: T,
  ) {
    self.update(|v| *v = value);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn component() -> ComponentId {
    new_component()
  }

  #[test]
  fn update_marks_only_readers() {
    let (a, b) = (component(), component());
    let sa = building(a, || {
      let s = create_signal(1);
      s.get();
      s
    });
    building(b, || create_signal(2).get());
    sa.update(|v| *v += 1);
    assert_eq!(take_dirty().into_iter().collect::<Vec<_>>(), vec![a]);
    dispose(a);
    dispose(b);
  }

  #[test]
  fn user_code_may_use_other_signals() {
    let a = component();
    let (x, y) = building(a, || (create_signal(1), create_signal(10)));
    x.update(|v| *v += y.get());
    assert_eq!(x.map(|v| *v + y.get()), 21);
    dispose(a);
  }

  #[test]
  fn reading_inside_own_update_is_a_clear_error() {
    let a = component();
    let x = building(a, || create_signal(1));
    let mut inner = None;
    x.update(|_| inner = Some(x.try_map(|v| *v)));
    assert_eq!(inner, Some(Err(StateError::InUse)));
    dispose(a);
  }

  #[test]
  fn stale_handle_never_reads_new_state() {
    let a = component();
    let old = building(a, || create_signal(String::from("old")));
    dispose(a);
    let b = component();
    let new = building(b, || create_signal(String::from("new")));
    assert_eq!(new.index, old.index, "the slot is reused");
    assert_eq!(old.try_map(Clone::clone), Err(StateError::Disposed));
    assert_eq!(old.try_update(|_| {}), Err(StateError::Disposed));
    assert_eq!(new.get(), "new");
    dispose(b);
  }

  #[test]
  fn a_late_change_is_logged_and_dropped() {
    let a = component();
    let x = building(a, || create_signal(1));
    dispose(a);
    let log = crate::log::capture();
    let line = line!() + 1;
    x.update(|v| *v += 1);
    x.set(5);
    let records = log.records();
    assert_eq!(records.len(), 2, "{records:?}");
    for (record, at) in records.iter().zip([line, line + 1]) {
      assert_eq!(record.level, crate::log::Level::Warning);
      assert_eq!(record.part, "state");
      assert!(
        record
          .message
          .contains(&format!("reactive.rs:{at} was dropped")),
        "names the call's line: {}",
        record.message
      );
      assert!(record.message.contains("has been removed"));
    }
    // `try_update` says so, and logs nothing.
    assert_eq!(x.try_update(|_| {}), Err(StateError::Disposed));
    assert_eq!(log.records().len(), 2);
  }

  #[test]
  #[should_panic(
    expected = "this state belonged to a component that has been removed"
  )]
  fn a_late_read_still_panics() {
    let a = component();
    let x = building(a, || create_signal(1));
    dispose(a);
    x.get();
  }

  #[test]
  #[should_panic(expected = "this state is already being changed")]
  fn a_change_inside_its_own_update_still_panics() {
    let a = component();
    let x = building(a, || create_signal(1));
    x.update(|_| x.set(2));
  }

  #[test]
  #[should_panic(expected = "state can only be made while a component builds")]
  fn state_outside_a_build_panics() {
    create_signal(0);
  }

  #[test]
  fn dispose_removes_subscriptions_both_ways() {
    let (owner, reader) = (component(), component());
    let s = building(owner, || create_signal(0));
    building(reader, || s.get());
    assert_eq!(runtime_stats().subscriptions, 1);
    dispose(owner);
    assert_eq!(
      runtime_stats(),
      RuntimeStats {
        components: 1,
        values: 0,
        subscriptions: 0
      }
    );
    dispose(reader);
    assert_eq!(runtime_stats(), RuntimeStats::default());
  }
}
