use std::cmp::Ordering;

pub use crate::values::Boolean;
pub use crate::values::Time;
pub use engine::wire::Decimal as Priority;

pub(super) fn compare_priorities(a: &Priority, b: &Priority) -> Ordering {
    let (a_sign, a_integer, a_fraction) = digits(a);
    let (b_sign, b_integer, b_fraction) = digits(b);
    a_sign.cmp(&b_sign).then_with(|| {
        let magnitude =
            (a_integer.len(), a_integer, a_fraction).cmp(&(b_integer.len(), b_integer, b_fraction));
        if a_sign < 0 {
            magnitude.reverse()
        } else {
            magnitude
        }
    })
}

fn digits(priority: &Priority) -> (i8, &str, &str) {
    let text = priority.as_str();
    let (sign, magnitude) = match text.strip_prefix('-') {
        Some(magnitude) => (-1, magnitude),
        None => (1, text),
    };
    let (integer, fraction) = magnitude.split_once('.').unwrap_or((magnitude, ""));
    (sign, integer, fraction)
}
