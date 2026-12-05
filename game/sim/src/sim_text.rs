//! How the sim writes a number into a message, the same on every machine (`SimText.cs`).

/// The sim's number text (C# `SimText`).
pub struct SimText;

impl SimText {
    /// A float as GDScript's %s writes it: a whole one with its ".0".
    pub fn num(value: f64) -> String {
        if value.is_nan() {
            return "nan".to_string();
        }

        if value.is_infinite() {
            return if value > 0.0 { "inf" } else { "-inf" }.to_string();
        }

        let text = Self::round_trip(value);
        if !text.contains('.') && !text.contains('E') {
            text + ".0"
        } else {
            text
        }
    }

    /// A float as GDScript's %.Nf writes it, to so many decimals: the number's own digits,
    /// exactly, a tie rounded to the even digit as C's printf rounds it, and its sign the
    /// float's own, a zero's too. Worked in whole numbers, so every machine writes the same
    /// text.
    pub fn fixed(value: f64, decimals: u32) -> String {
        Self::fixed_signed(value, decimals, false)
    }

    /// `fixed`, as %+.Nf writes it where `plus` is set: a plus before a number not negative.
    pub fn fixed_signed(value: f64, decimals: u32, plus: bool) -> String {
        let negative = (value.to_bits() as i64) < 0;
        let sign = if negative {
            "-"
        } else if plus {
            "+"
        } else {
            ""
        };
        if value.is_nan() {
            return "nan".to_string();
        }

        if value.is_infinite() {
            return format!("{sign}inf");
        }

        let bits = value.to_bits() & 0x7FFFFFFFFFFFFFFF;
        let mut exponent = (bits >> 52) as i32;
        let mut mantissa = bits & 0xFFFFFFFFFFFFF;
        if exponent == 0 {
            exponent = 1;
        } else {
            mantissa |= 1u64 << 52;
        }

        // The number is mantissa × 2^(exponent − 1075); scaled by 10^decimals it is a whole
        // number over a power of two, rounded here to the nearest whole, ties to even.
        let power = exponent - 1075;
        let mut scaled = Whole::from_u64(mantissa);
        for _ in 0..decimals {
            scaled.mul_small(10);
        }

        let whole = if power >= 0 {
            scaled.shl(power as u32);
            scaled
        } else {
            let shift = (-power) as u32;
            let half = scaled.bit(shift - 1);
            let below_half = scaled.any_below(shift - 1);
            let mut whole = scaled;
            whole.shr(shift);
            if half && (below_half || whole.is_odd()) {
                whole.add_one();
            }

            whole
        };

        let mut digits = whole.to_decimal();
        if decimals == 0 {
            return format!("{sign}{digits}");
        }

        let decimals = decimals as usize;
        if digits.len() <= decimals {
            digits = "0".repeat(decimals - digits.len() + 1) + &digits;
        }

        let point = digits.len() - decimals;
        format!("{sign}{}.{}", &digits[..point], &digits[point..])
    }

    /// A double as .NET's `ToString("R", CultureInfo.InvariantCulture)` writes it (since
    /// .NET Core 3.0): the shortest digits that read back to it, fixed-point while its point
    /// falls within seventeen digits (or within its own count, if more) and no further than
    /// three zeros after it, otherwise `d.dddE+XX`. What `SimText.Num` and the vectors'
    /// `ToString` write.
    pub fn round_trip(value: f64) -> String {
        if value.is_nan() {
            return "NaN".to_string();
        }

        if value.is_infinite() {
            return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
        }

        let negative = (value.to_bits() as i64) < 0;
        let sign = if negative { "-" } else { "" };
        if value == 0.0 {
            return format!("{sign}0");
        }

        // Rust's `{:e}` writes the shortest digits that read back, the nearest of them.
        let shortest = format!("{:e}", value.abs());
        let (mantissa, exponent) = shortest
            .split_once('e')
            .expect("a number written in scientific notation");
        let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
        let exponent: i32 = exponent.parse().expect("a whole exponent");
        let scale = exponent + 1;

        // Where the number lies exactly halfway between two of those, Rust takes the greater
        // and .NET the even one.
        if digits.ends_with(['1', '3', '5', '7', '9'])
            && is_halfway_under(value.abs(), &digits, scale)
        {
            let last = digits.pop().expect("a digit") as u8;
            digits.push((last - 1) as char);
        }

        let digits = digits.trim_end_matches('0');
        let most = (digits.len() as i32).max(17);

        let mut text = String::from(sign);
        if scale > most || scale < -3 {
            text.push_str(&digits[..1]);
            if digits.len() > 1 {
                text.push('.');
                text.push_str(&digits[1..]);
            }

            let written = scale - 1;
            text.push('E');
            text.push(if written < 0 { '-' } else { '+' });
            text.push_str(&format!("{:02}", written.abs()));
            return text;
        }

        if scale > 0 {
            let scale = scale as usize;
            if digits.len() <= scale {
                text.push_str(digits);
                text.push_str(&"0".repeat(scale - digits.len()));
            } else {
                text.push_str(&digits[..scale]);
                text.push('.');
                text.push_str(&digits[scale..]);
            }
        } else {
            text.push_str("0.");
            text.push_str(&"0".repeat((-scale) as usize));
            text.push_str(digits);
        }

        text
    }
}

/// Whether a positive double is exactly half a unit of the last digit under the digits
/// given, `0.d1d2…dn × 10^scale`: whether (2·digits − 1) × 10^(scale − n) / 2 is it.
fn is_halfway_under(value: f64, digits: &str, scale: i32) -> bool {
    let Ok(whole) = digits.parse::<u64>() else {
        return false;
    };

    let bits = value.to_bits();
    let biased = (bits >> 52) as i32;
    let mut mantissa = bits & 0xFFFFFFFFFFFFF;
    let exponent = if biased == 0 {
        1 - 1075
    } else {
        mantissa |= 1u64 << 52;
        biased - 1075
    };

    // value × 2 = mantissa × 2^(exponent + 1); the halfway point × 2 = (2·digits − 1) × 10^k.
    let k = scale - digits.len() as i32;
    let mut ours = Whole::from_u64(mantissa);
    let mut theirs = Whole::from_u64(2 * whole - 1);
    let twos = exponent + 1;
    if twos >= 0 {
        ours.shl(twos as u32);
    } else {
        theirs.shl((-twos) as u32);
    }

    for _ in 0..k.unsigned_abs() {
        if k >= 0 {
            theirs.mul_small(10);
        } else {
            ours.mul_small(10);
        }
    }

    ours.limbs == theirs.limbs
}

/// A whole number of any size, as 32-bit limbs from the least: what `fixed` needs of
/// C#'s `BigInteger`.
struct Whole {
    limbs: Vec<u32>,
}

impl Whole {
    fn from_u64(value: u64) -> Self {
        let mut whole = Whole {
            limbs: vec![value as u32, (value >> 32) as u32],
        };
        whole.trim();
        whole
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn mul_small(&mut self, by: u32) {
        let mut carry = 0u64;
        for limb in &mut self.limbs {
            let product = (*limb as u64) * (by as u64) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }

        if carry != 0 {
            self.limbs.push(carry as u32);
        }
    }

    fn shl(&mut self, bits: u32) {
        if self.limbs.is_empty() {
            return;
        }

        let whole_limbs = (bits / 32) as usize;
        let rest = bits % 32;
        if rest != 0 {
            let mut carry = 0u32;
            for limb in &mut self.limbs {
                let next = *limb >> (32 - rest);
                *limb = (*limb << rest) | carry;
                carry = next;
            }

            if carry != 0 {
                self.limbs.push(carry);
            }
        }

        let mut shifted = vec![0u32; whole_limbs];
        shifted.extend_from_slice(&self.limbs);
        self.limbs = shifted;
    }

    fn shr(&mut self, bits: u32) {
        let whole_limbs = (bits / 32) as usize;
        if whole_limbs >= self.limbs.len() {
            self.limbs.clear();
            return;
        }

        self.limbs.drain(..whole_limbs);
        let rest = bits % 32;
        if rest != 0 {
            let count = self.limbs.len();
            for index in 0..count {
                let high = if index + 1 < count {
                    self.limbs[index + 1] << (32 - rest)
                } else {
                    0
                };
                self.limbs[index] = (self.limbs[index] >> rest) | high;
            }
        }

        self.trim();
    }

    fn bit(&self, at: u32) -> bool {
        let limb = (at / 32) as usize;
        limb < self.limbs.len() && (self.limbs[limb] >> (at % 32)) & 1 != 0
    }

    /// Whether any bit under the given one is set.
    fn any_below(&self, at: u32) -> bool {
        let whole_limbs = (at / 32) as usize;
        if self.limbs.iter().take(whole_limbs).any(|limb| *limb != 0) {
            return true;
        }

        let rest = at % 32;
        rest != 0
            && whole_limbs < self.limbs.len()
            && self.limbs[whole_limbs] & ((1u32 << rest) - 1) != 0
    }

    fn is_odd(&self) -> bool {
        self.limbs.first().is_some_and(|limb| limb & 1 != 0)
    }

    fn add_one(&mut self) {
        for limb in &mut self.limbs {
            let (sum, over) = limb.overflowing_add(1);
            *limb = sum;
            if !over {
                return;
            }
        }

        self.limbs.push(1);
    }

    fn to_decimal(&self) -> String {
        if self.limbs.is_empty() {
            return "0".to_string();
        }

        let mut limbs = self.limbs.clone();
        let mut chunks: Vec<u32> = Vec::new();
        while !limbs.is_empty() {
            let mut rest = 0u64;
            for limb in limbs.iter_mut().rev() {
                let value = (rest << 32) | (*limb as u64);
                *limb = (value / 1_000_000_000) as u32;
                rest = value % 1_000_000_000;
            }

            chunks.push(rest as u32);
            while limbs.last() == Some(&0) {
                limbs.pop();
            }
        }

        let mut text = chunks.last().map(|c| c.to_string()).unwrap_or_default();
        for chunk in chunks.iter().rev().skip(1) {
            text.push_str(&format!("{chunk:09}"));
        }

        text
    }
}

#[cfg(test)]
mod tests {
    use super::SimText;

    #[test]
    fn numbers_are_written_with_their_point() {
        assert_eq!(SimText::num(2.0), "2.0");
        assert_eq!(SimText::num(-11.375), "-11.375");
        assert_eq!(SimText::num(f64::NAN), "nan");
        assert_eq!(SimText::num(f64::NEG_INFINITY), "-inf");
        assert_eq!(SimText::num(f64::INFINITY), "inf");
        assert_eq!(SimText::num(-0.0), "-0.0");
        assert_eq!(SimText::num(0.1), "0.1");
    }

    /// What .NET 10 wrote for `double.ToString("R", CultureInfo.InvariantCulture)`.
    #[test]
    fn round_trip_is_dotnets_r() {
        let cases: [(f64, &str); 24] = [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (-60.0, "-60"),
            (0.1, "0.1"),
            (1.0 / 3.0, "0.3333333333333333"),
            (1e14, "100000000000000"),
            (1e15, "1000000000000000"),
            (1e16, "10000000000000000"),
            (1e17, "1E+17"),
            (123e15, "1.23E+17"),
            (1234567890123456.0, "1234567890123456"),
            (12345678901234567.0, "12345678901234568"),
            (0.0001, "0.0001"),
            (0.00001, "1E-05"),
            (0.000123, "0.000123"),
            (0.0000123, "1.23E-05"),
            (f64::MAX, "1.7976931348623157E+308"),
            (4.9e-324, "5E-324"),
            (1e100, "1E+100"),
            (2064.970766002494, "2064.970766002494"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::INFINITY, "Infinity"),
        ];
        for (value, text) in cases {
            assert_eq!(SimText::round_trip(value), text, "{value:e}");
        }

        // Exactly halfway between two shortest texts, .NET writes the even one.
        let halfway: [(u64, &str); 4] = [
            (0x42e882ed89d144b4, "215604880378405.62"),
            (0x431096e8a0dfa0ed, "1167381375739963.2"),
            (0xc319c7f514265d3d, "-1814182459184975.2"),
            (0x431802f2be15e661, "1689660258875800.2"),
        ];
        for (bits, text) in halfway {
            assert_eq!(SimText::round_trip(f64::from_bits(bits)), text);
        }
    }

    #[test]
    fn fixed_writes_the_exact_digits_ties_to_even() {
        assert_eq!(SimText::fixed(2.0, 2), "2.00");
        assert_eq!(SimText::fixed(-0.0, 1), "-0.0");
        assert_eq!(SimText::fixed(0.0, 0), "0");
        assert_eq!(SimText::fixed_signed(0.0, 3, true), "+0.000");
        assert_eq!(SimText::fixed_signed(-1.5, 1, true), "-1.5");
        assert_eq!(SimText::fixed(0.125, 2), "0.12");
        assert_eq!(SimText::fixed(0.375, 2), "0.38");
        assert_eq!(SimText::fixed(2.5, 0), "2");
        assert_eq!(SimText::fixed(3.5, 0), "4");
        // 0.1 is a little over a tenth, 0.15 a little under.
        assert_eq!(SimText::fixed(0.15, 1), "0.1");
        assert_eq!(SimText::fixed(1.005, 2), "1.00");
        assert_eq!(SimText::fixed(0.001, 2), "0.00");
        assert_eq!(SimText::fixed(123.456, 3), "123.456");
        assert_eq!(SimText::fixed(1e22, 1), "10000000000000000000000.0");
        assert_eq!(SimText::fixed(f64::NAN, 2), "nan");
        assert_eq!(SimText::fixed(f64::NEG_INFINITY, 2), "-inf");
        assert_eq!(SimText::fixed_signed(f64::INFINITY, 2, true), "+inf");
        assert_eq!(
            SimText::fixed(f64::MAX, 0),
            "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858368"
        );
        assert_eq!(SimText::fixed(4.9e-324, 3), "0.000");
    }
}
