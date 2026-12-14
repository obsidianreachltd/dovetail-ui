//! Line breaking, as Unicode Standard Annex #14 (UAX #14) sets out for
//! Unicode 17 (M26, D0031): where a line may end, and where it must.
//!
//! The rules are applied in order to each place between two characters,
//! from LB4 to LB31. Combining marks join the character before them
//! (LB9), and the properties a rule asks about are that character's.

use super::line_tables::{
  EAST_ASIAN, FINAL_PUNCTUATION, INITIAL_PUNCTUATION, LINE_BREAK,
  PICTOGRAPHIC_UNASSIGNED, SA_MARKS,
};

/// The short name the rules and the generated tables use.
pub(crate) use LineBreakClass as Lb;

/// A Line_Break class (UAX #14, table 1).
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineBreakClass {
  Bk,
  Cr,
  Lf,
  Cm,
  Nl,
  Sg,
  Wj,
  Zw,
  Gl,
  Sp,
  Zwj,
  B2,
  Ba,
  Bb,
  Hy,
  Cb,
  Cl,
  Cp,
  Ex,
  In,
  Ns,
  Op,
  Qu,
  Is,
  Nu,
  Po,
  Pr,
  Sy,
  Ai,
  Ak,
  Al,
  Ap,
  As,
  Cj,
  Eb,
  Em,
  H2,
  H3,
  Hl,
  Hh,
  Id,
  Jl,
  Jv,
  Jt,
  Ri,
  Sa,
  Vf,
  Vi,
  Xx,
}

fn find<T: Copy>(
  ranges: &[(u32, u32, T)],
  c: char,
) -> Option<T> {
  let c = c as u32;
  let i = ranges.partition_point(|r| r.1 < c);
  ranges.get(i).filter(|r| r.0 <= c).map(|r| r.2)
}

fn within(
  ranges: &[(u32, u32)],
  c: char,
) -> bool {
  let c = c as u32;
  let i = ranges.partition_point(|r| r.1 < c);
  ranges.get(i).is_some_and(|r| r.0 <= c)
}

/// The character's Line_Break class, as the Unicode data gives it.
pub fn line_break_class(c: char) -> Lb {
  find(LINE_BREAK, c).unwrap_or(Lb::Xx)
}

/// A character, as the rules see it.
#[derive(Clone, Copy)]
struct Item {
  /// Where it starts, in bytes.
  at: usize,
  /// Its class after LB1 and LB10.
  class: Lb,
  /// East_Asian_Width F, W or H.
  east_asian: bool,
  /// An opening quotation mark (Pi).
  initial: bool,
  /// A closing quotation mark (Pf).
  closing: bool,
  /// U+25CC DOTTED CIRCLE, which LB28a names.
  dotted_circle: bool,
  /// An unassigned Extended_Pictographic character.
  pictograph: bool,
  /// The class of the character just before it in the text, before LB9
  /// joined any marks: for LB8a.
  before: Option<Lb>,
}

/// LB1: the classes that resolve to others with no context.
fn resolve(c: char) -> Lb {
  match line_break_class(c) {
    Lb::Ai | Lb::Sg | Lb::Xx => Lb::Al,
    Lb::Sa if within(SA_MARKS, c) => Lb::Cm,
    Lb::Sa => Lb::Al,
    Lb::Cj => Lb::Ns,
    other => other,
  }
}

/// The characters of `text` as the rules see them: a mark that joins the
/// character before it (LB9) is left out, and a mark that cannot is an
/// alphabetic letter (LB10).
fn items(text: &str) -> Vec<Item> {
  let mut out: Vec<Item> = Vec::new();
  let mut before = None;
  for (at, c) in text.char_indices() {
    let class = resolve(c);
    let joins = matches!(class, Lb::Cm | Lb::Zwj)
      && out.last().is_some_and(|b| {
        !matches!(b.class, Lb::Bk | Lb::Cr | Lb::Lf | Lb::Nl | Lb::Sp | Lb::Zw)
      });
    if joins {
      before = Some(class);
      continue;
    }
    out.push(Item {
      at,
      class: if matches!(class, Lb::Cm | Lb::Zwj) {
        Lb::Al
      } else {
        class
      },
      east_asian: within(EAST_ASIAN, c),
      initial: within(INITIAL_PUNCTUATION, c),
      closing: within(FINAL_PUNCTUATION, c),
      dotted_circle: c == '\u{25CC}',
      pictograph: within(PICTOGRAPHIC_UNASSIGNED, c),
      before,
    });
    // LB8a looks at the character itself, before LB10 made it a letter.
    before = Some(class);
  }
  out
}

/// What happens between two characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Between {
  /// No break.
  Keep,
  /// A line may end here.
  May,
  /// A line must end here.
  Must,
}

/// The rules for the place before item `i` (LB4 to LB31).
#[allow(clippy::too_many_lines)]
fn between(
  t: &[Item],
  i: usize,
) -> Between {
  use Between::{Keep, May, Must};
  use Lb::*;
  let a = t[i - 1].class;
  let b = t[i].class;
  let class = |k: Option<usize>| k.map(|k| t[k].class);
  let next = (i + 1 < t.len()).then_some(i + 1);
  // The last item before `i` that is not a space.
  let before_spaces = (0..i).rev().find(|&k| t[k].class != Sp);
  let before_spaces_class = class(before_spaces);

  // LB4, LB5.
  if a == Bk {
    return Must;
  }
  if a == Cr && b == Lf {
    return Keep;
  }
  if matches!(a, Cr | Lf | Nl) {
    return Must;
  }
  // LB6, LB7.
  if matches!(b, Bk | Cr | Lf | Nl | Sp | Zw) {
    return Keep;
  }
  // LB8: ZW SP* ÷
  if before_spaces_class == Some(Zw) {
    return May;
  }
  // LB8a: ZWJ ×
  if t[i].before == Some(Zwj) {
    return Keep;
  }
  // LB9 is in `items`. LB11.
  if a == Wj || b == Wj {
    return Keep;
  }
  // LB12, LB12a.
  if a == Gl {
    return Keep;
  }
  if b == Gl && !matches!(a, Sp | Ba | Hy | Hh) {
    return Keep;
  }
  // LB13.
  if matches!(b, Cl | Cp | Ex | Sy) {
    return Keep;
  }
  // LB14: OP SP* ×
  if before_spaces_class == Some(Op) {
    return Keep;
  }
  // LB15a: (sot | BK | CR | LF | NL | OP | QU | GL | SP | ZW) [Pi&QU] SP* ×
  if let Some(k) = before_spaces
    && t[k].class == Qu
    && t[k].initial
    && (k == 0
      || matches!(t[k - 1].class, Bk | Cr | Lf | Nl | Op | Qu | Gl | Sp | Zw))
  {
    return Keep;
  }
  // LB15b: × [Pf&QU] (SP | GL | WJ | CL | QU | CP | EX | IS | SY | BK | CR
  // | LF | NL | ZW | eot)
  if b == Qu
    && t[i].closing
    && class(next).is_none_or(|n| {
      matches!(
        n,
        Sp | Gl | Wj | Cl | Qu | Cp | Ex | Is | Sy | Bk | Cr | Lf | Nl | Zw
      )
    })
  {
    return Keep;
  }
  // LB15c: SP ÷ IS NU
  if a == Sp && b == Is && class(next) == Some(Nu) {
    return May;
  }
  // LB15d: × IS
  if b == Is {
    return Keep;
  }
  // LB16: (CL | CP) SP* × NS
  if matches!(before_spaces_class, Some(Cl | Cp)) && b == Ns {
    return Keep;
  }
  // LB17: B2 SP* × B2
  if before_spaces_class == Some(B2) && b == B2 {
    return Keep;
  }
  // LB18: SP ÷
  if a == Sp {
    return May;
  }
  // LB19: × [QU - Pi]; [QU - Pf] ×
  if b == Qu && !t[i].initial {
    return Keep;
  }
  if a == Qu && !t[i - 1].closing {
    return Keep;
  }
  // LB19a.
  let ea = |k: Option<usize>| k.is_some_and(|k| t[k].east_asian);
  let before_a = i.checked_sub(2);
  if b == Qu && !t[i - 1].east_asian {
    return Keep;
  }
  if b == Qu && (next.is_none() || !ea(next)) {
    return Keep;
  }
  if a == Qu && !t[i].east_asian {
    return Keep;
  }
  if a == Qu && (before_a.is_none() || !ea(before_a)) {
    return Keep;
  }
  // LB20: ÷ CB; CB ÷
  if a == Cb || b == Cb {
    return May;
  }
  // LB20a: (sot | BK | CR | LF | NL | SP | ZW | CB | GL) (HY | HH) × (AL | HL)
  if matches!(a, Hy | Hh)
    && matches!(b, Al | Hl)
    && class(before_a)
      .is_none_or(|c| matches!(c, Bk | Cr | Lf | Nl | Sp | Zw | Cb | Gl))
  {
    return Keep;
  }
  // LB21.
  if matches!(b, Ba | Hy | Ns | Hh) || a == Bb {
    return Keep;
  }
  // LB21a: HL (HY | HH) × [^HL]
  if matches!(a, Hy | Hh) && class(before_a) == Some(Hl) && b != Hl {
    return Keep;
  }
  // LB21b: SY × HL
  if a == Sy && b == Hl {
    return Keep;
  }
  // LB22: × IN
  if b == In {
    return Keep;
  }
  // LB23.
  if matches!(a, Al | Hl) && b == Nu || a == Nu && matches!(b, Al | Hl) {
    return Keep;
  }
  // LB23a.
  if a == Pr && matches!(b, Id | Eb | Em)
    || matches!(a, Id | Eb | Em) && b == Po
  {
    return Keep;
  }
  // LB24.
  if matches!(a, Pr | Po) && matches!(b, Al | Hl)
    || matches!(a, Al | Hl) && matches!(b, Pr | Po)
  {
    return Keep;
  }
  // LB25: numbers, as the rules' explicit list.
  // Whether a number ends at item `k`: NU (SY | IS)* ending there.
  let number_ends = |k: Option<usize>| -> bool {
    let Some(mut k) = k else {
      return false;
    };
    loop {
      match t[k].class {
        Nu => return true,
        Sy | Is if k > 0 => k -= 1,
        _ => return false,
      }
    }
  };
  if matches!(a, Cl | Cp) && matches!(b, Po | Pr) && number_ends(before_a) {
    return Keep;
  }
  if matches!(b, Po | Pr) && number_ends(Some(i - 1)) {
    return Keep;
  }
  let after_next = (i + 2 < t.len()).then_some(i + 2);
  if matches!(a, Po | Pr) {
    if b == Op && class(next) == Some(Nu) {
      return Keep;
    }
    if b == Op && class(next) == Some(Is) && class(after_next) == Some(Nu) {
      return Keep;
    }
    if b == Nu {
      return Keep;
    }
  }
  if matches!(a, Hy | Is) && b == Nu {
    return Keep;
  }
  if b == Nu && number_ends(Some(i - 1)) {
    return Keep;
  }
  // LB26.
  if a == Jl && matches!(b, Jl | Jv | H2 | H3)
    || matches!(a, Jv | H2) && matches!(b, Jv | Jt)
    || matches!(a, Jt | H3) && b == Jt
  {
    return Keep;
  }
  // LB27.
  if matches!(a, Jl | Jv | Jt | H2 | H3) && b == Po
    || a == Pr && matches!(b, Jl | Jv | Jt | H2 | H3)
  {
    return Keep;
  }
  // LB28.
  if matches!(a, Al | Hl) && matches!(b, Al | Hl) {
    return Keep;
  }
  // LB28a.
  let aksara = |k: usize| matches!(t[k].class, Ak | As) || t[k].dotted_circle;
  let ak_or_circle = |k: usize| t[k].class == Ak || t[k].dotted_circle;
  if a == Ap && aksara(i) {
    return Keep;
  }
  if aksara(i - 1) && matches!(b, Vf | Vi) {
    return Keep;
  }
  if a == Vi && before_a.is_some_and(aksara) && ak_or_circle(i) {
    return Keep;
  }
  if aksara(i - 1) && aksara(i) && class(next) == Some(Vf) {
    return Keep;
  }
  // LB29: IS × (AL | HL)
  if a == Is && matches!(b, Al | Hl) {
    return Keep;
  }
  // LB30.
  if matches!(a, Al | Hl | Nu) && b == Op && !t[i].east_asian
    || a == Cp && !t[i - 1].east_asian && matches!(b, Al | Hl | Nu)
  {
    return Keep;
  }
  // LB30a: regional indicators in pairs.
  if a == Ri && b == Ri {
    let run = (0..i)
      .rev()
      .take_while(|&k| t[k].class == Ri)
      .count();
    if run % 2 == 1 {
      return Keep;
    }
  }
  // LB30b.
  if b == Em && (a == Eb || t[i - 1].pictograph) {
    return Keep;
  }
  // LB31.
  May
}

/// Where lines may end in `text`, as byte offsets after which a line may
/// end, in order, each with whether it must (after a line break, LB4 and
/// LB5). The end of the text is always the last, and must (LB3); the
/// start never is (LB2).
///
/// ```
/// use dovetail_text::line_breaks;
///
/// // A line may end after "one ", and must after the line break.
/// assert_eq!(
///   line_breaks("one two\nthree"),
///   [(4, false), (8, true), (13, true)]
/// );
/// ```
pub fn line_breaks(text: &str) -> Vec<(usize, bool)> {
  let t = items(text);
  let mut out = Vec::new();
  for i in 1..t.len() {
    match between(&t, i) {
      Between::Keep => {},
      Between::May => out.push((t[i].at, false)),
      Between::Must => out.push((t[i].at, true)),
    }
  }
  if !text.is_empty() {
    out.push((text.len(), true));
  }
  out
}
