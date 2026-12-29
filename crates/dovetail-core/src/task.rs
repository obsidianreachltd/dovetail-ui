//! Long-running work on other threads (M11), and timers (M20).
//!
//! [`spawn_task`] runs work on a thread of its own. The work reports
//! progress and checks whether it was cancelled through a [`TaskContext`].
//! Progress and the end are given to callbacks on the UI thread when
//! [`run_task_messages`] is called. The desktop crate calls it when a task
//! wakes it through the waker installed with [`set_task_waker`].
//!
//! [`Task::after`] is a timer on the UI thread, with no thread of its own
//! (D0027). It is due at a time on the UI thread's clock ([`now`]), and
//! [`run_task_messages`] fires the timers that are due. The desktop wakes at
//! [`next_timer`]; a test moves a [`TestClock`](crate::host::TestClock) instead.
//!
//! Each timer and task belongs to the component that was the [`owner`]
//! when it started (D0046). When that component is removed, its timers and
//! tasks end at once: their callbacks are dropped without being called, and
//! a task's work is cancelled. Work started with no owner runs to its end.
//!
//! [`spawn_task_with`] starts work at a [`TaskPriority`], which the task's own
//! thread asks for, through what the desktop installs with
//! [`set_task_priority_setter`] (D0057).
//!
//! [`now`]: crate::now
//! [`owner`]: crate::owner

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use crate::reactive::{self, ComponentId};
use crate::view::Callback;

/// How far a task has got.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
  /// The part done, from 0 to 1, when the task knows it.
  pub fraction: Option<f32>,
  /// What the task is doing now, for people to read.
  pub message: String,
}

/// How a task ended.
#[derive(Debug, PartialEq)]
pub enum TaskEnd<T, E> {
  /// The work finished and gave this.
  Done(T),
  /// The work failed, and gave this error.
  Failed(E),
  /// The task was cancelled, and its work stopped with an error.
  Cancelled,
  /// The work panicked, with this message, or its thread could not start.
  Panicked(String),
}

/// The error work gives when it stops because its task was cancelled,
/// from [`TaskContext::check`] and [`TaskContext::sleep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("the task was cancelled")
  }
}

impl std::error::Error for Cancelled {}

/// How soon a task's work needs the processor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TaskPriority {
  /// As any other thread's work.
  #[default]
  Normal,
  /// Work that can wait, such as an index or a check no one has asked for.
  /// It gives way to painting and input, on the GPU as well on macOS, and
  /// takes longer, the more so on a busy computer.
  Background,
}

type SetPriority = fn(TaskPriority) -> bool;

static SETTER: Mutex<Option<SetPriority>> = Mutex::new(None);

/// Installs what gives the calling thread a priority, and says whether the
/// system allowed it, or removes it with `None`. The desktop crate installs
/// one while it runs. Without one every task runs at
/// [`TaskPriority::Normal`].
pub fn set_task_priority_setter(setter: Option<fn(TaskPriority) -> bool>) {
  *SETTER
    .lock()
    .unwrap_or_else(PoisonError::into_inner) = setter;
}

type Wake = Arc<dyn Fn() + Send + Sync>;

static WAKER: Mutex<Option<Wake>> = Mutex::new(None);

/// Installs what wakes the UI thread when a task has a message for it, or
/// removes it with `None`. The desktop crate installs one while it runs.
pub fn set_task_waker(waker: Option<Arc<dyn Fn() + Send + Sync>>) {
  *WAKER
    .lock()
    .unwrap_or_else(PoisonError::into_inner) = waker;
}

fn wake() {
  let waker = WAKER
    .lock()
    .unwrap_or_else(PoisonError::into_inner)
    .clone();
  if let Some(waker) = waker {
    waker();
  }
}

type Outcome = Result<Option<Box<dyn Any + Send>>, String>;

#[derive(Default)]
struct Inbox {
  progress: Option<Progress>,
  end: Option<Outcome>,
}

#[derive(Default)]
struct Shared {
  cancelled: AtomicBool,
  inbox: Mutex<Inbox>,
  /// Whether the work should run at [`TaskPriority::Background`], and
  /// whether its thread does.
  background_wanted: AtomicBool,
  background: AtomicBool,
  /// The thread is still to ask for the priority wanted.
  priority_changed: AtomicBool,
  /// The task's own thread, once it runs.
  thread: OnceLock<ThreadId>,
}

impl Shared {
  fn want(
    &self,
    priority: TaskPriority,
  ) {
    let background = priority == TaskPriority::Background;
    if self
      .background_wanted
      .swap(background, Ordering::Relaxed)
      != background
    {
      self
        .priority_changed
        .store(true, Ordering::Release);
    }
  }

  /// Asks the system for the priority wanted, if it changed. A thread can
  /// change only its own on some systems, so this does nothing on others
  /// that the work gave its context to.
  fn follow_priority(&self) {
    if !self.priority_changed.load(Ordering::Relaxed)
      || self.thread.get() != Some(&std::thread::current().id())
      || !self
        .priority_changed
        .swap(false, Ordering::Acquire)
    {
      return;
    }
    let background = self.background_wanted.load(Ordering::Relaxed);
    let setter = *SETTER
      .lock()
      .unwrap_or_else(PoisonError::into_inner);
    let priority = if background {
      TaskPriority::Background
    } else {
      TaskPriority::Normal
    };
    if background != self.background.load(Ordering::Relaxed)
      && setter.is_some_and(|set| set(priority))
    {
      self
        .background
        .store(background, Ordering::Relaxed);
    }
  }

  fn inbox(&self) -> std::sync::MutexGuard<'_, Inbox> {
    self
      .inbox
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
  }
}

/// What the work of a task is given: it reports progress, and says
/// whether the task was cancelled. It can be sent to other threads.
#[derive(Clone)]
pub struct TaskContext(Arc<Shared>);

impl std::fmt::Debug for TaskContext {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("TaskContext")
      .field("cancelled", &self.is_cancelled())
      .finish_non_exhaustive()
  }
}

impl TaskContext {
  /// Reports progress: the part done, from 0 to 1, and what the task is
  /// doing. Only the latest report reaches the UI thread, so this can be
  /// called often.
  pub fn progress(
    &self,
    fraction: f32,
    message: impl Into<String>,
  ) {
    self.report(Progress {
      fraction: Some(fraction.clamp(0.0, 1.0)),
      message: message.into(),
    });
  }

  /// Reports progress when the part done is not known.
  pub fn report(
    &self,
    progress: Progress,
  ) {
    self.0.follow_priority();
    let first = self
      .0
      .inbox()
      .progress
      .replace(progress)
      .is_none();
    // The UI thread is woken once for reports that pile up.
    if first {
      wake();
    }
  }

  /// True once the task has been cancelled. Work should check it often,
  /// and return an error soon after.
  pub fn is_cancelled(&self) -> bool {
    self.0.follow_priority();
    self.0.cancelled.load(Ordering::Relaxed)
  }

  /// The priority the task's thread has now. It is not always the one asked
  /// for: the system may refuse, and without a desktop, as in a test with
  /// no window, it is always [`TaskPriority::Normal`].
  pub fn priority(&self) -> TaskPriority {
    self.0.follow_priority();
    if self.0.background.load(Ordering::Relaxed) {
      TaskPriority::Background
    } else {
      TaskPriority::Normal
    }
  }

  /// Whether the work should go on: `?` on it stops work whose error
  /// comes from [`Cancelled`].
  ///
  /// # Errors
  ///
  /// [`Cancelled`] once the task has been cancelled.
  pub fn check(&self) -> Result<(), Cancelled> {
    if self.is_cancelled() {
      Err(Cancelled)
    } else {
      Ok(())
    }
  }

  /// Waits for `time`, or less if the task is cancelled meanwhile.
  ///
  /// # Errors
  ///
  /// [`Cancelled`] when the task was cancelled before the whole time
  /// passed.
  pub fn sleep(
    &self,
    time: Duration,
  ) -> Result<(), Cancelled> {
    let step = Duration::from_millis(10);
    let mut left = time;
    while !left.is_zero() {
      self.check()?;
      let now = left.min(step);
      std::thread::sleep(now);
      left -= now;
    }
    self.check()
  }
}

struct Entry {
  shared: Arc<Shared>,
  on_progress: Option<Callback<Progress>>,
  on_end: Box<dyn Fn(Outcome)>,
  /// For a timer: when it is due on the UI thread's clock.
  due: Option<Instant>,
  /// The component it ends with, if any (D0046).
  owner: Option<ComponentId>,
}

thread_local! {
  static TASKS: RefCell<BTreeMap<u64, Entry>> = const { RefCell::new(BTreeMap::new()) };
  static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// A task started with [`spawn_task`]. It is a small handle that can be
/// copied into closures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Task(u64);

impl Task {
  /// Asks the task to stop. Its work sees this through
  /// [`TaskContext::is_cancelled`].
  pub fn cancel(self) {
    // What is dropped as the thread ends may cancel its tasks when they
    // are gone already.
    let timer = TASKS
      .try_with(|t| {
        t.borrow().get(&self.0).is_some_and(|e| {
          e.shared.cancelled.store(true, Ordering::Relaxed);
          e.due.is_some()
        })
      })
      .unwrap_or(false);
    // A cancelled timer ends at the next run of messages.
    if timer {
      wake();
    }
  }

  /// True until the task's end has been given to its callback, or until
  /// the component that owns it is removed.
  pub fn is_running(self) -> bool {
    TASKS.with_borrow(|t| t.contains_key(&self.0))
  }

  /// Changes how soon the task's work needs the processor, as when the user
  /// starts to wait for work begun at [`TaskPriority::Background`].
  ///
  /// The work's own thread makes the change, the next time the work uses its
  /// [`TaskContext`] to check for cancelling or to report progress. Linux
  /// usually refuses to raise a priority again, so the work then goes on in
  /// the background; [`TaskContext::priority`] says what it has. It does
  /// nothing to a timer, or to a task that has ended.
  pub fn set_priority(
    self,
    priority: TaskPriority,
  ) {
    TASKS.with_borrow(|t| {
      if let Some(e) = t.get(&self.0) {
        e.shared.want(priority);
      }
    });
  }

  /// Calls `then` on the UI thread once `delay` has passed, unless the
  /// returned task is cancelled first.
  ///
  /// The time is on the UI thread's clock ([`now`](crate::now)), and the
  /// callback comes from [`run_task_messages`] once it is due.
  ///
  /// The timer belongs to the component that is the [`owner`](crate::owner)
  /// when it starts: the one building, or the one whose event handler or
  /// callback is running. If that component is removed first, as when its
  /// window closes, the timer ends and `then` is never called. So `then` may
  /// change the component's state with `update` (D0046).
  ///
  /// ```
  /// use std::time::Duration;
  /// use dovetail_core::{BuildContext, Callback, Component, Task, Tree, View};
  /// use dovetail_core::host::{TestClock, run_task_messages, timers_waiting};
  ///
  /// struct Notice;
  ///
  /// impl Component for Notice {
  ///   type Props = ();
  ///
  ///   fn build(_: &(), cx: &mut BuildContext<'_>) -> View {
  ///     let shown = cx.use_state(|| true);
  ///     // Hides the notice after five seconds. Started once, in the first
  ///     // build, so it belongs to `Notice`.
  ///     cx.use_state(|| {
  ///       Task::after(
  ///         Duration::from_secs(5),
  ///         Callback::new(move |()| shown.set(false)),
  ///       )
  ///     });
  ///     View::Empty
  ///   }
  /// }
  ///
  /// let clock = TestClock::install();
  /// let mut tree = Tree::new();
  /// tree.mount(View::component::<Notice>(()));
  /// assert_eq!(timers_waiting(), 1);
  /// // The notice goes before its timer is due, and its timer goes with it.
  /// tree.unmount();
  /// assert_eq!(timers_waiting(), 0);
  /// clock.advance(Duration::from_secs(10));
  /// run_task_messages();
  /// # dovetail_core::host::set_clock(None);
  /// ```
  ///
  /// A timer that must fire even after its component has gone, such as
  /// one that saves, starts with no owner:
  ///
  /// ```
  /// # use std::time::Duration;
  /// # use dovetail_core::{Callback, Task, with_owner};
  /// # fn save() {}
  /// let task = with_owner(None, || {
  ///   Task::after(Duration::from_secs(1), Callback::new(|()| save()))
  /// });
  /// # task.cancel();
  /// ```
  pub fn after(
    delay: Duration,
    then: Callback<()>,
  ) -> Task {
    let id = NEXT.get();
    NEXT.set(id + 1);
    let entry = Entry {
      shared: Arc::new(Shared::default()),
      on_progress: None,
      on_end: Box::new(move |outcome: Outcome| {
        if matches!(outcome, Ok(Some(_))) {
          then.call(());
        }
      }),
      due: Some(crate::clock::now() + delay),
      owner: reactive::owner(),
    };
    TASKS.with_borrow_mut(|t| t.insert(id, entry));
    // The new timer is shown as running.
    reactive::notify_change();
    Task(id)
  }
}

/// Runs `work` on a thread of its own. `on_progress` is told what the work
/// reports, and `on_end` how it ended: what it gave, its error, that it
/// was cancelled, or that it panicked. Both are called on this thread, by
/// [`run_task_messages`].
///
/// Work that is cancelled should return an error soon after; the task
/// then ends as [`TaskEnd::Cancelled`]. [`TaskContext::check`] gives one.
///
/// The task belongs to the component that is the [`owner`](crate::owner)
/// when it starts: the one building, or the one whose event handler or
/// callback is running. If that component is removed first, as when its
/// window closes, the task is cancelled, so [`TaskContext::check`] stops
/// its work, and neither `on_progress` nor `on_end` is called again. So
/// both may change the component's state with `update` (D0046).
///
/// ```
/// use dovetail_core::{Callback, Cancelled, TaskEnd, spawn_task};
///
/// let task = spawn_task(
///   |cx| {
///     let mut total = 0u64;
///     for n in 0..1_000u64 {
///       // Stops here once the task is cancelled, or its owner removed.
///       cx.check()?;
///       total += n;
///     }
///     Ok::<_, Cancelled>(total)
///   },
///   None,
///   Callback::new(|end: TaskEnd<u64, Cancelled>| {
///     // Here a component would show `end` with `update`.
///     let _ = end;
///   }),
/// );
/// # task.cancel();
/// ```
///
/// Work that must go on after its component has gone, such as saving a
/// file the user asked to save, starts with no owner, through
/// [`with_owner(None, ..)`](crate::with_owner). Its callbacks then must
/// not assume the component is still there.
///
/// The work runs at the priority of any other thread. Work that can wait
/// starts with [`spawn_task_with`], so that it does not slow painting.
pub fn spawn_task<T: Send + 'static, E: Send + 'static>(
  work: impl FnOnce(&TaskContext) -> Result<T, E> + Send + 'static,
  on_progress: Option<Callback<Progress>>,
  on_end: Callback<TaskEnd<T, E>>,
) -> Task {
  spawn_task_with(TaskPriority::Normal, work, on_progress, on_end)
}

/// Runs `work` as [`spawn_task`] does, at `priority`.
///
/// A thread that keeps the processor busy can make each frame take twice as
/// long to paint, even while the UI thread is free. Work at
/// [`TaskPriority::Background`] does not, but takes longer itself, so choose
/// it for work no one is waiting for. [`Task::set_priority`] raises it when
/// someone does.
///
/// The priority is that of the task's own thread. Threads the work starts
/// itself may not share it.
///
/// ```
/// use dovetail_core::{
///   Callback, Cancelled, TaskEnd, TaskPriority, spawn_task_with,
/// };
///
/// let task = spawn_task_with(
///   TaskPriority::Background,
///   |cx| {
///     cx.check()?;
///     Ok::<_, Cancelled>("indexed")
///   },
///   None,
///   Callback::new(|_: TaskEnd<&str, Cancelled>| {}),
/// );
/// // The user opened the search box, and waits for the index.
/// task.set_priority(TaskPriority::Normal);
/// # task.cancel();
/// ```
pub fn spawn_task_with<T: Send + 'static, E: Send + 'static>(
  priority: TaskPriority,
  work: impl FnOnce(&TaskContext) -> Result<T, E> + Send + 'static,
  on_progress: Option<Callback<Progress>>,
  on_end: Callback<TaskEnd<T, E>>,
) -> Task {
  let id = NEXT.get();
  NEXT.set(id + 1);
  let shared = Arc::new(Shared::default());
  shared.want(priority);
  let seen = Arc::clone(&shared);
  let entry = Entry {
    shared: Arc::clone(&shared),
    on_progress,
    on_end: Box::new(move |outcome: Outcome| {
      let cancelled = seen.cancelled.load(Ordering::Relaxed);
      let end = match outcome {
        Ok(Some(value)) => match value.downcast::<Result<T, E>>() {
          Ok(value) => match *value {
            Ok(value) => TaskEnd::Done(value),
            Err(_) if cancelled => TaskEnd::Cancelled,
            Err(e) => TaskEnd::Failed(e),
          },
          Err(_) => TaskEnd::Panicked("the result had the wrong type".into()),
        },
        Ok(None) => TaskEnd::Cancelled,
        Err(message) => TaskEnd::Panicked(message),
      };
      on_end.call(end);
    }),
    due: None,
    owner: reactive::owner(),
  };
  TASKS.with_borrow_mut(|t| t.insert(id, entry));
  let cx = TaskContext(shared);
  let spawned = std::thread::Builder::new()
    .name(format!("dovetail-task-{id}"))
    .spawn(move || {
      let _ = cx.0.thread.set(std::thread::current().id());
      cx.0.follow_priority();
      let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&cx)));
      let outcome = match result {
        Ok(value) => Ok(Some(Box::new(value) as Box<dyn Any + Send>)),
        Err(panic) => Err(panic_message(&*panic)),
      };
      cx.0.inbox().end = Some(outcome);
      wake();
    });
  if let Err(e) = spawned {
    let shared = TASKS.with_borrow(|t| Arc::clone(&t[&id].shared));
    shared.inbox().end = Some(Err(format!("the task could not start: {e}")));
  }
  // The new task is shown as running.
  reactive::notify_change();
  Task(id)
}

fn panic_message(panic: &(dyn Any + Send)) -> String {
  if let Some(s) = panic.downcast_ref::<&str>() {
    (*s).to_owned()
  } else if let Some(s) = panic.downcast_ref::<String>() {
    s.clone()
  } else {
    "the task panicked".into()
  }
}

/// Gives the tasks' progress and ends to their callbacks. Returns how many
/// messages there were. The desktop crate calls it when a task wakes it;
/// tests without a desktop call it themselves.
pub fn run_task_messages() -> usize {
  let mut count = run_timers_due(crate::clock::now());
  let ids: Vec<u64> = TASKS.with_borrow(|t| {
    t.iter()
      .filter(|(_, e)| e.due.is_none())
      .map(|(id, _)| *id)
      .collect()
  });
  for id in ids {
    let Some((shared, on_progress)) = TASKS.with_borrow(|t| {
      t.get(&id)
        .map(|e| (Arc::clone(&e.shared), e.on_progress.clone()))
    }) else {
      continue;
    };
    let (progress, end) = {
      let mut inbox = shared.inbox();
      (inbox.progress.take(), inbox.end.take())
    };
    if let (Some(progress), Some(on_progress)) = (progress, on_progress) {
      count += 1;
      on_progress.call(progress);
    }
    if let Some(end) = end {
      count += 1;
      // Removed first, so the callback sees the task as ended.
      if let Some(entry) = TASKS.with_borrow_mut(|t| t.remove(&id)) {
        (entry.on_end)(end);
      }
    }
  }
  count
}

/// Ends the timers and tasks owned by component `id`, which is being
/// removed (D0046). A task's work is told it was cancelled. Their callbacks
/// are dropped without being called. Returns how many ended.
pub(crate) fn end_owned_by(id: ComponentId) -> usize {
  let ended: Vec<Entry> = TASKS.with_borrow_mut(|t| {
    if t.is_empty() {
      return Vec::new();
    }
    let ids: Vec<u64> = t
      .iter()
      .filter(|(_, e)| e.owner == Some(id))
      .map(|(task, _)| *task)
      .collect();
    ids
      .into_iter()
      .filter_map(|task| t.remove(&task))
      .collect()
  });
  for entry in &ended {
    entry
      .shared
      .cancelled
      .store(true, Ordering::Relaxed);
  }
  let count = ended.len();
  // The callbacks drop here, with the list released, so their `Drop` may
  // start or end other tasks.
  drop(ended);
  count
}

/// How many tasks have not ended yet, timers included.
pub fn tasks_running() -> usize {
  TASKS.with_borrow(BTreeMap::len)
}

/// How many timers from [`Task::after`] are waiting.
pub fn timers_waiting() -> usize {
  TASKS.with_borrow(|t| t.values().filter(|e| e.due.is_some()).count())
}

/// When the next timer is due, on the UI thread's clock. A cancelled timer
/// is due at once, so it ends.
pub fn next_timer() -> Option<Instant> {
  let now = crate::clock::now();
  TASKS.with_borrow(|t| {
    t.values()
      .filter_map(|e| {
        let due = e.due?;
        Some(if e.shared.cancelled.load(Ordering::Relaxed) {
          now
        } else {
          due
        })
      })
      .min()
  })
}

/// When the first timer not cancelled that is due by `limit` is due.
pub(crate) fn next_due_by(limit: Instant) -> Option<Instant> {
  TASKS.with_borrow(|t| {
    t.values()
      .filter(|e| !e.shared.cancelled.load(Ordering::Relaxed))
      .filter_map(|e| e.due)
      .filter(|&due| due <= limit)
      .min()
  })
}

/// Fires the timers due by `now`, earliest first, and ends the cancelled
/// ones. Returns how many ended.
pub(crate) fn run_timers_due(now: Instant) -> usize {
  let mut due: Vec<(Instant, u64)> = TASKS.with_borrow(|t| {
    t.iter()
      .filter_map(|(id, e)| {
        let at = e.due?;
        let cancelled = e.shared.cancelled.load(Ordering::Relaxed);
        (cancelled || at <= now).then_some((at, *id))
      })
      .collect()
  });
  due.sort();
  let mut count = 0;
  for (_, id) in due {
    // Removed first, so the callback sees the timer as ended.
    let Some(entry) = TASKS.with_borrow_mut(|t| t.remove(&id)) else {
      continue;
    };
    count += 1;
    let fired = !entry.shared.cancelled.load(Ordering::Relaxed);
    let outcome: Outcome = if fired {
      Ok(Some(Box::new(()) as Box<dyn Any + Send>))
    } else {
      Ok(None)
    };
    (entry.on_end)(outcome);
  }
  count
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::rc::Rc;
  use std::time::Instant;

  fn wait_for(task: Task) {
    let start = Instant::now();
    while task.is_running() {
      assert!(start.elapsed() < Duration::from_secs(10), "task too slow");
      run_task_messages();
      std::thread::sleep(Duration::from_millis(5));
    }
  }

  /// State kept to the end of its thread cancels its timers as it is
  /// dropped, when the tasks may be gone already.
  #[test]
  fn a_task_can_be_cancelled_as_its_thread_ends() {
    struct Timer(Task, std::sync::mpsc::Sender<()>);
    impl Drop for Timer {
      fn drop(&mut self) {
        self.0.cancel();
        let _ = self.1.send(());
      }
    }
    thread_local! {
      static KEPT: RefCell<Option<Timer>> = const { RefCell::new(None) };
      static KEPT_TOO: RefCell<Option<Timer>> = const { RefCell::new(None) };
    }
    let (tell, told) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
      let timer =
        || Task::after(Duration::from_secs(60), Callback::new(|()| {}));
      // One is made ready before the tasks and one after, so whichever
      // order the system drops them in, one outlives the tasks.
      KEPT.set(None);
      let first = timer();
      KEPT.set(Some(Timer(first, tell.clone())));
      KEPT_TOO.set(Some(Timer(timer(), tell)));
    });
    thread.join().expect("the thread ended");
    assert_eq!(told.iter().count(), 2, "both were cancelled");
  }

  /// The only test that installs a setter, as it is shared by all threads.
  /// Each priority is asked for on the task's own thread.
  #[test]
  fn a_task_asks_for_its_priority_on_its_own_thread() {
    use std::sync::mpsc::channel;
    static ASKED: Mutex<Vec<(ThreadId, TaskPriority)>> = Mutex::new(Vec::new());
    set_task_priority_setter(Some(|priority| {
      let id = std::thread::current().id();
      ASKED.lock().unwrap().push((id, priority));
      true
    }));
    let (started, has_started) = channel();
    let (go_on, may_go_on) = channel::<()>();
    let (raised, was_raised) = channel();
    let task = spawn_task_with(
      TaskPriority::Background,
      move |cx| {
        let me = std::thread::current().id();
        started.send((me, cx.priority())).unwrap();
        may_go_on.recv().unwrap();
        // Another thread that has the context keeps its own priority.
        let other = cx.clone();
        let seen = std::thread::spawn(move || {
          other.is_cancelled();
          other.priority()
        });
        let seen = seen.join().unwrap();
        cx.check()?;
        raised.send((seen, cx.priority())).unwrap();
        Ok::<_, Cancelled>(())
      },
      None,
      Callback::new(|_: TaskEnd<(), Cancelled>| {}),
    );
    let (thread, first) = has_started.recv().unwrap();
    assert_eq!(first, TaskPriority::Background);
    task.set_priority(TaskPriority::Normal);
    go_on.send(()).unwrap();
    assert_eq!(
      was_raised.recv().unwrap(),
      (TaskPriority::Background, TaskPriority::Normal)
    );
    wait_for(task);
    set_task_priority_setter(None);
    assert_eq!(
      *ASKED.lock().unwrap(),
      [
        (thread, TaskPriority::Background),
        (thread, TaskPriority::Normal)
      ],
      "nothing is asked for a task at the normal priority"
    );
  }

  #[test]
  fn a_task_reports_progress_and_its_result() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let ended = Rc::new(RefCell::new(None));
    let (s, e) = (Rc::clone(&seen), Rc::clone(&ended));
    let task = spawn_task(
      |cx| {
        for i in 1..=4 {
          cx.progress(i as f32 / 4.0, format!("step {i}"));
          std::thread::sleep(Duration::from_millis(20));
        }
        Ok::<_, Cancelled>(42)
      },
      Some(Callback::new(move |p: Progress| s.borrow_mut().push(p))),
      Callback::new(move |end| *e.borrow_mut() = Some(end)),
    );
    assert!(task.is_running());
    wait_for(task);
    assert_eq!(*ended.borrow(), Some(TaskEnd::Done(42)));
    let seen = seen.borrow();
    assert!(!seen.is_empty(), "some progress was seen");
    assert!(
      seen
        .windows(2)
        .all(|w| w[0].fraction <= w[1].fraction),
      "progress only goes up: {seen:?}"
    );
  }

  #[test]
  fn a_cancelled_task_ends_as_cancelled() {
    let ended = Rc::new(RefCell::new(None));
    let e = Rc::clone(&ended);
    let task = spawn_task(
      |cx| -> Result<(), Cancelled> {
        loop {
          cx.check()?;
          std::thread::sleep(Duration::from_millis(2));
        }
      },
      None,
      Callback::new(move |end| *e.borrow_mut() = Some(end)),
    );
    std::thread::sleep(Duration::from_millis(30));
    run_task_messages();
    assert!(task.is_running(), "still running before the cancel");
    task.cancel();
    wait_for(task);
    assert_eq!(*ended.borrow(), Some(TaskEnd::Cancelled));
  }

  #[test]
  fn a_panic_ends_the_task_as_panicked() {
    let ended = Rc::new(RefCell::new(None));
    let e = Rc::clone(&ended);
    let task = spawn_task(
      |_| -> Result<(), Cancelled> { panic!("broken on purpose") },
      None,
      Callback::new(move |end| *e.borrow_mut() = Some(end)),
    );
    wait_for(task);
    assert_eq!(
      *ended.borrow(),
      Some(TaskEnd::Panicked("broken on purpose".into()))
    );
  }

  #[test]
  fn an_error_ends_the_task_as_failed() {
    let ended = Rc::new(RefCell::new(None));
    let e = Rc::clone(&ended);
    let task = spawn_task(
      |_| Err::<(), _>("no such file"),
      None,
      Callback::new(move |end| *e.borrow_mut() = Some(end)),
    );
    wait_for(task);
    assert_eq!(*ended.borrow(), Some(TaskEnd::Failed("no such file")));
  }

  #[test]
  fn after_calls_back_unless_cancelled() {
    let calls = Rc::new(std::cell::Cell::new(0));
    let c = Rc::clone(&calls);
    let kept = Task::after(
      Duration::from_millis(20),
      Callback::new(move |()| c.set(c.get() + 1)),
    );
    let c = Rc::clone(&calls);
    let dropped = Task::after(
      Duration::from_secs(5),
      Callback::new(move |()| c.set(c.get() + 100)),
    );
    dropped.cancel();
    wait_for(kept);
    wait_for(dropped);
    assert_eq!(calls.get(), 1);
  }

  #[test]
  fn removing_a_component_ends_only_its_own_timers_and_tasks() {
    let (mine, other) = (reactive::new_component(), reactive::new_component());
    let calls = Rc::new(std::cell::Cell::new(0));
    let timer = |owner| {
      let c = Rc::clone(&calls);
      reactive::with_owner(owner, || {
        Task::after(
          Duration::from_secs(60),
          Callback::new(move |()| c.set(c.get() + 1)),
        )
      })
    };
    let (a, b, free) = (timer(Some(mine)), timer(Some(other)), timer(None));
    let work = reactive::with_owner(Some(mine), || {
      spawn_task(
        |cx| -> Result<(), Cancelled> {
          loop {
            cx.check()?;
            std::thread::sleep(Duration::from_millis(2));
          }
        },
        None,
        Callback::new(|_: TaskEnd<(), Cancelled>| panic!("never called")),
      )
    });
    assert_eq!(end_owned_by(mine), 2);
    assert!(!a.is_running() && !work.is_running());
    assert!(b.is_running() && free.is_running());
    // Its work stops, and its end is dropped.
    std::thread::sleep(Duration::from_millis(30));
    run_task_messages();
    assert_eq!(end_owned_by(mine), 0);
    reactive::dispose(other);
    assert!(!b.is_running());
    free.cancel();
    wait_for(free);
    assert_eq!(calls.get(), 0);
    reactive::dispose(mine);
  }

  #[test]
  fn a_test_clock_fires_timers_in_order_at_their_time() {
    let clock = crate::host::TestClock::install();
    let start = crate::now();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let timer = |ms: u64, name: &'static str| {
      let s = Rc::clone(&seen);
      Task::after(
        Duration::from_millis(ms),
        Callback::new(move |()| {
          s.borrow_mut().push((name, crate::now() - start));
        }),
      )
    };
    timer(300, "late");
    let first = timer(100, "early");
    let cancelled = timer(200, "cancelled");
    cancelled.cancel();
    assert_eq!(
      next_timer(),
      Some(start),
      "the cancelled timer ends at once"
    );
    // Nothing fires while the clock stands still, however long it takes.
    std::thread::sleep(Duration::from_millis(20));
    run_task_messages();
    assert!(seen.borrow().is_empty());
    assert!(!cancelled.is_running());
    assert_eq!(next_timer(), Some(start + Duration::from_millis(100)));

    assert_eq!(clock.advance(Duration::from_millis(250)), 1);
    assert!(!first.is_running());
    assert_eq!(clock.advance(Duration::from_millis(250)), 1);
    assert_eq!(
      *seen.borrow(),
      [
        ("early", Duration::from_millis(100)),
        ("late", Duration::from_millis(300)),
      ]
    );
    assert_eq!(crate::now() - start, Duration::from_millis(500));
    assert_eq!(next_timer(), None);
    crate::host::set_clock(None);
  }

  #[test]
  fn a_timer_that_sets_another_fires_both_in_one_advance() {
    let clock = crate::host::TestClock::install();
    let count = Rc::new(std::cell::Cell::new(0));
    fn again(count: Rc<std::cell::Cell<u32>>) {
      let c = Rc::clone(&count);
      Task::after(
        Duration::from_millis(40),
        Callback::new(move |()| {
          c.set(c.get() + 1);
          if c.get() < 5 {
            again(Rc::clone(&c));
          }
        }),
      );
    }
    again(Rc::clone(&count));
    // Five frames 40 ms apart, as an animation sets its next frame.
    assert_eq!(clock.advance(Duration::from_secs(1)), 5);
    assert_eq!(count.get(), 5);
    crate::host::set_clock(None);
  }
}
