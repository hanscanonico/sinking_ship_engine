//! The sim's own sine, cosine, tangent, arc functions and power (`ExactMath.cs`).
//!
//! The same bits on every platform, since nothing here asks the platform's C library. Each
//! is worked in 64-bit arithmetic from additions, multiplications, divisions, a square root
//! and a floor (which IEEE 754 rounds one way) and from a number's own bits; no expression
//! here is a fused multiply-add (docs/porting.md). A NaN answered is always the one NaN.
//!
//! The algorithms and their constants are FreeBSD msun's, which are fdlibm's
//! (<https://github.com/freebsd/freebsd-src/tree/main/lib/msun/src>: k_sin.c, k_cos.c,
//! k_tan.c, e_rem_pio2.c, k_rem_pio2.c, s_sin.c, s_cos.c, s_tan.c, s_atan.c, e_atan2.c,
//! e_asin.c, e_pow.c), each within one unit in the last place of the true value, with
//! one correction to the power's constants, told where they stand. Their notice:
//!
//! > Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//! >
//! > Developed at SunSoft, a Sun Microsystems, Inc. business.
//! > Permission to use, copy, modify, and distribute this
//! > software is freely granted, provided that this notice
//! > is preserved.
//!
//! and k_tan.c's: Copyright 2004 Sun Microsystems, Inc. All Rights Reserved. Permission
//! to use, copy, modify, and distribute this software is freely granted, provided that
//! this notice is preserved.
//!
//! A constant's comment is its bits; `tests/exact_math.rs` holds a table of answers to the
//! bit (`tests/golden/exact_math.txt`).

// fdlibm's constants as written, and its loops and late assignments as C# keeps them, so
// the two read line for line.
#![allow(
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::unreadable_literal,
    clippy::needless_late_init,
    clippy::explicit_counter_loop
)]

use crate::sim_math::SimMath;

/// The sim's own trigonometry and power (C# `ExactMath`).
pub struct ExactMath;

const TWO24: f64 = 16777216.0;
const TWO_M24: f64 = 5.9604644775390625e-08;
const TWO53: f64 = 9007199254740992.0;

// Scalbn's steps: 2^1023, and 2^-1022 × 2^53.
const TWO_TO_1023: f64 = f64::from_bits(0x7FE0000000000000);
const TWO_TO_MINUS_969: f64 = f64::from_bits(0x0360000000000000);

/// The one NaN: the quiet one a division of nothing by nothing gives on x86-64.
const NAN: f64 = f64::from_bits(0xFFF8000000000000);

// k_sin.c
const S1: f64 = -1.66666666666666324348e-01; // 0xBFC5555555555549
const S2: f64 = 8.33333333332248946124e-03; // 0x3F8111111110F8A6
const S3: f64 = -1.98412698298579493134e-04; // 0xBF2A01A019C161D5
const S4: f64 = 2.75573137070700676789e-06; // 0x3EC71DE357B1FE7D
const S5: f64 = -2.50507602534068634195e-08; // 0xBE5AE5E68A2B9CEB
const S6: f64 = 1.58969099521155010221e-10; // 0x3DE5D93A5ACFD57C

// k_cos.c
const C1: f64 = 4.16666666666666019037e-02; // 0x3FA555555555554C
const C2: f64 = -1.38888888888741095749e-03; // 0xBF56C16C16C15177
const C3: f64 = 2.48015872894767294178e-05; // 0x3EFA01A019CB1590
const C4: f64 = -2.75573143513906633035e-07; // 0xBE927E4F809C52AD
const C5: f64 = 2.08757232129817482790e-09; // 0x3E21EE9EBDB4B1C4
const C6: f64 = -1.13596475577881948265e-11; // 0xBDA8FAE9BE8838D4

// k_tan.c
const T0: f64 = 3.33333333333334091986e-01; // 0x3FD5555555555563
const T1: f64 = 1.33333333333201242699e-01; // 0x3FC111111110FE7A
const T2: f64 = 5.39682539762260521377e-02; // 0x3FABA1BA1BB341FE
const T3: f64 = 2.18694882948595424599e-02; // 0x3F9664F48406D637
const T4: f64 = 8.86323982359930005737e-03; // 0x3F8226E3E96E8493
const T5: f64 = 3.59207910759131235356e-03; // 0x3F6D6D22C9560328
const T6: f64 = 1.45620945432529025516e-03; // 0x3F57DBC8FEE08315
const T7: f64 = 5.88041240820264096874e-04; // 0x3F4344D8F2F26501
const T8: f64 = 2.46463134818469906812e-04; // 0x3F3026F71A8D1068
const T9: f64 = 7.81794442939557092300e-05; // 0x3F147E88A03792A6
const T10: f64 = 7.14072491382608190305e-05; // 0x3F12B80F32F0A7E9
const T11: f64 = -1.85586374855275456654e-05; // 0xBEF375CBDB605373
const T12: f64 = 2.59073051863633712884e-05; // 0x3EFB2A7074BF7AD4
const PI_OVER_4: f64 = 7.85398163397448278999e-01; // 0x3FE921FB54442D18
const PI_OVER_4_LOW: f64 = 3.06161699786838301793e-17; // 0x3C81A62633145C07

// e_rem_pio2.c
const INV_PI_OVER_2: f64 = 6.36619772367581382433e-01; // 0x3FE45F306DC9C883
const PI_OVER_2_A: f64 = 1.57079632673412561417e+00; // 0x3FF921FB54400000
const PI_OVER_2_A_TAIL: f64 = 6.07710050650619224932e-11; // 0x3DD0B4611A626331
const PI_OVER_2_B: f64 = 6.07710050630396597660e-11; // 0x3DD0B4611A600000
const PI_OVER_2_B_TAIL: f64 = 2.02226624879595063154e-21; // 0x3BA3198A2E037073
const PI_OVER_2_C: f64 = 2.02226624871116645580e-21; // 0x3BA3198A2E000000
const PI_OVER_2_C_TAIL: f64 = 8.47842766036889956997e-32; // 0x397B839A252049C1

/// 1.5 × 2^52: adding and taking it away rounds to the nearest whole number, a half to the even one.
const ROUNDER: f64 = 6755399441055744.0;

// s_atan.c
const ATAN_HALF_HIGH: f64 = 4.63647609000806093515e-01; // 0x3FDDAC670561BB4F
const ATAN_ONE_HIGH: f64 = 7.85398163397448278999e-01; // 0x3FE921FB54442D18
const ATAN_THREE_HALVES_HIGH: f64 = 9.82793723247329054082e-01; // 0x3FEF730BD281F69B
const ATAN_INF_HIGH: f64 = 1.57079632679489655800e+00; // 0x3FF921FB54442D18
const ATAN_HALF_LOW: f64 = 2.26987774529616870924e-17; // 0x3C7A2B7F222F65E2
const ATAN_ONE_LOW: f64 = 3.06161699786838301793e-17; // 0x3C81A62633145C07
const ATAN_THREE_HALVES_LOW: f64 = 1.39033110312309984516e-17; // 0x3C7007887AF0CBBD
const ATAN_INF_LOW: f64 = 6.12323399573676603587e-17; // 0x3C91A62633145C07
const A0: f64 = 3.33333333333329318027e-01; // 0x3FD555555555550D
const A1: f64 = -1.99999999998764832476e-01; // 0xBFC999999998EBC4
const A2: f64 = 1.42857142725034663711e-01; // 0x3FC24924920083FF
const A3: f64 = -1.11111104054623557880e-01; // 0xBFBC71C6FE231671
const A4: f64 = 9.09088713343650656196e-02; // 0x3FB745CDC54C206E
const A5: f64 = -7.69187620504482999495e-02; // 0xBFB3B0F2AF749A6D
const A6: f64 = 6.66107313738753120669e-02; // 0x3FB10D66A0D03D51
const A7: f64 = -5.83357013379057348645e-02; // 0xBFADDE2D52DEFD9A
const A8: f64 = 4.97687799461593236017e-02; // 0x3FA97B4B24760DEB
const A9: f64 = -3.65315727442169155270e-02; // 0xBFA2B4442C6A6C2F
const A10: f64 = 1.62858201153657823623e-02; // 0x3F90AD3AE322DA11

// e_atan2.c
const PI_HIGH: f64 = 3.1415926535897931160e+00; // 0x400921FB54442D18
const PI_LOW: f64 = 1.2246467991473531772e-16; // 0x3CA1A62633145C07

// e_asin.c
const PI_OVER_2_HIGH: f64 = 1.57079632679489655800e+00; // 0x3FF921FB54442D18
const PI_OVER_2_LOW: f64 = 6.12323399573676603587e-17; // 0x3C91A62633145C07
const PS0: f64 = 1.66666666666666657415e-01; // 0x3FC5555555555555
const PS1: f64 = -3.25565818622400915405e-01; // 0xBFD4D61203EB6F7D
const PS2: f64 = 2.01212532134862925881e-01; // 0x3FC9C1550E884455
const PS3: f64 = -4.00555345006794114027e-02; // 0xBFA48228B5688F3B
const PS4: f64 = 7.91534994289814532176e-04; // 0x3F49EFE07501B288
const PS5: f64 = 3.47933107596021167570e-05; // 0x3F023DE10DFDF709
const QS1: f64 = -2.40339491173441421878e+00; // 0xC0033A271C8A2D4B
const QS2: f64 = 2.02094576023350569471e+00; // 0x40002AE59C598AC8
const QS3: f64 = -6.88283971605453293030e-01; // 0xBFE6066C1B8D0159
const QS4: f64 = 7.70381505559019352791e-02; // 0x3FB3B8C5B12E9282

// e_pow.c
const DP_HIGH: f64 = 5.84962487220764160156e-01; // 0x3FE2B80340000000
const DP_LOW: f64 = 1.35003920212974897128e-08; // 0x3E4CFDEB43CFD006
const L1: f64 = 5.99999999999994648725e-01; // 0x3FE3333333333303
const L2: f64 = 4.28571428578550184252e-01; // 0x3FDB6DB6DB6FABFF
const L3: f64 = 3.33333329818377432918e-01; // 0x3FD55555518F264D
const L4: f64 = 2.72728123808534006489e-01; // 0x3FD17460A91D4101
const L5: f64 = 2.30660745775561754067e-01; // 0x3FCD864A93C9DB65
const L6: f64 = 2.06975017800338417784e-01; // 0x3FCA7E284A454EEF
const P1: f64 = 1.66666666666666019037e-01; // 0x3FC555555555553E
const P2: f64 = -2.77777777770155933842e-03; // 0xBF66C16C16BEBD93
const P3: f64 = 6.61375632143793436117e-05; // 0x3F11566AAF25DE2C
const P4: f64 = -1.65339022054652515390e-06; // 0xBEBBBD41C5D26BF1
const P5: f64 = 4.13813679705723846039e-08; // 0x3E66376972BEA4D0
const LG2: f64 = 6.93147180559945286227e-01; // 0x3FE62E42FEFA39EF
const LG2_HIGH: f64 = 6.93147182464599609375e-01; // 0x3FE62E4300000000
const LG2_LOW: f64 = -1.90465429995776804525e-09; // 0xBE205C610CA86C39
const OVT: f64 = 8.0085662595372944372e-17; // 0x3C971547652B82FE
const CP: f64 = 9.61796693925975554329e-01; // 0x3FEEC709DC3A03FD
const CP_HIGH: f64 = 9.61796700954437255859e-01; // 0x3FEEC709E0000000
const CP_LOW: f64 = -7.02846165095275826516e-09; // 0xBE3E2FE0145B01F5
const INV_LN2: f64 = 1.44269504088896338700e+00; // 0x3FF71547652B82FE

// 1/ln 2 in two parts, the first of twenty-one bits. fdlibm's own first part
// (0x3FF7154760000000) has twenty-four, three more than its comment says and than
// the product below has room for: there its power is a hundred units in the last
// place out, for a number within 2^-20 of one to a power past 2^31. These two are
// not fdlibm's; the second is 1/ln 2 less the first, rounded.
const INV_LN2_HIGH: f64 = 1.44269466400146484375e+00; // 0x3FF7154700000000
const INV_LN2_LOW: f64 = 3.76887498563609911454e-07; // 0x3E994AE0BF85DDF4

/// k_rem_pio2.c: 2/π, twenty-four bits a number, the first after the point.
const TWO_OVER_PI: [i32; 66] = [
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163,
    0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129,
    0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C,
    0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF,
    0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292,
    0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3,
    0x91615E, 0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA,
    0x73A8C9, 0x60E27B, 0xC08C6B,
];

/// k_rem_pio2.c: π/2, twenty-four bits a number.
const PI_OVER_2_PARTS: [f64; 8] = [
    1.57079625129699707031e+00, // 0x3FF921FB40000000
    7.54978941586159635335e-08, // 0x3E74442D00000000
    5.39030252995776476554e-15, // 0x3CF8469880000000
    3.28200341580791294123e-22, // 0x3B78CC5160000000
    1.27065575308067607349e-29, // 0x39F01B8380000000
    1.22933308981111328932e-36, // 0x387A252040000000
    2.73370053816464559624e-44, // 0x36E3822280000000
    2.16741683877804819444e-51, // 0x3569F31D00000000
];

impl ExactMath {
    pub fn sin(x: f64) -> f64 {
        let ix = high(x) & 0x7fffffff;
        if ix <= 0x3fe921fb {
            // Under 2^-26 the sine is the angle, a zero's sign kept.
            return if ix < 0x3e500000 {
                x
            } else {
                kernel_sin(x, 0.0, false)
            };
        }

        if ix >= 0x7ff00000 {
            return NAN;
        }

        let (n, y0, y1) = rem_pi_over_2(x);
        match n & 3 {
            0 => kernel_sin(y0, y1, true),
            1 => kernel_cos(y0, y1),
            2 => -kernel_sin(y0, y1, true),
            _ => -kernel_cos(y0, y1),
        }
    }

    pub fn cos(x: f64) -> f64 {
        let ix = high(x) & 0x7fffffff;
        if ix <= 0x3fe921fb {
            return kernel_cos(x, 0.0);
        }

        if ix >= 0x7ff00000 {
            return NAN;
        }

        let (n, y0, y1) = rem_pi_over_2(x);
        match n & 3 {
            0 => kernel_cos(y0, y1),
            1 => -kernel_sin(y0, y1, true),
            2 => -kernel_cos(y0, y1),
            _ => kernel_sin(y0, y1, true),
        }
    }

    pub fn tan(x: f64) -> f64 {
        let ix = high(x) & 0x7fffffff;
        if ix <= 0x3fe921fb {
            return if ix < 0x3e400000 {
                x
            } else {
                kernel_tan(x, 0.0, 1)
            };
        }

        if ix >= 0x7ff00000 {
            return NAN;
        }

        let (n, y0, y1) = rem_pi_over_2(x);
        kernel_tan(y0, y1, 1 - ((n & 1) << 1))
    }

    pub fn atan(x: f64) -> f64 {
        let mut x = x;
        let hx = high(x);
        let ix = hx & 0x7fffffff;
        if ix >= 0x44100000 {
            // 2^66 and over.
            if ix > 0x7ff00000 || (ix == 0x7ff00000 && low(x) != 0) {
                return NAN;
            }

            return if hx > 0 {
                ATAN_INF_HIGH + ATAN_INF_LOW
            } else {
                -ATAN_INF_HIGH - ATAN_INF_LOW
            };
        }

        let id: i32;
        if ix < 0x3fdc0000 {
            // Under 7/16; under 2^-29 the arc is the number.
            if ix < 0x3e200000 {
                return x;
            }

            id = -1;
        } else {
            x = fabs(x);
            if ix < 0x3ff30000 {
                if ix < 0x3fe60000 {
                    id = 0;
                    x = ((2.0 * x) - 1.0) / (2.0 + x);
                } else {
                    id = 1;
                    x = (x - 1.0) / (x + 1.0);
                }
            } else if ix < 0x40038000 {
                id = 2;
                x = (x - 1.5) / (1.0 + (1.5 * x));
            } else {
                id = 3;
                x = -1.0 / x;
            }
        }

        let mut z = x * x;
        let w = z * z;
        let s1 = z * (A0 + (w * (A2 + (w * (A4 + (w * (A6 + (w * (A8 + (w * A10))))))))));
        let s2 = w * (A1 + (w * (A3 + (w * (A5 + (w * (A7 + (w * A9))))))));
        if id < 0 {
            return x - (x * (s1 + s2));
        }

        let (high_part, low_part) = match id {
            0 => (ATAN_HALF_HIGH, ATAN_HALF_LOW),
            1 => (ATAN_ONE_HIGH, ATAN_ONE_LOW),
            2 => (ATAN_THREE_HALVES_HIGH, ATAN_THREE_HALVES_LOW),
            _ => (ATAN_INF_HIGH, ATAN_INF_LOW),
        };

        z = high_part - (((x * (s1 + s2)) - low_part) - x);
        if hx < 0 {
            -z
        } else {
            z
        }
    }

    pub fn atan2(y: f64, x: f64) -> f64 {
        if x.is_nan() || y.is_nan() {
            return NAN;
        }

        let hx = high(x);
        let ix = hx & 0x7fffffff;
        let lx = low(x);
        let hy = high(y);
        let iy = hy & 0x7fffffff;
        let ly = low(y);
        if hx == 0x3ff00000 && lx == 0 {
            return Self::atan(y);
        }

        // Twice x's sign and y's.
        let mut m = ((hy >> 31) & 1) | ((hx >> 30) & 2);
        if iy == 0 && ly == 0 {
            return match m {
                0 | 1 => y,
                2 => PI_HIGH,
                _ => -PI_HIGH,
            };
        }

        if ix == 0 && lx == 0 {
            return if hy < 0 {
                -PI_OVER_2_HIGH
            } else {
                PI_OVER_2_HIGH
            };
        }

        if ix == 0x7ff00000 {
            if iy == 0x7ff00000 {
                return match m {
                    0 => PI_OVER_4,
                    1 => -PI_OVER_4,
                    2 => 3.0 * PI_OVER_4,
                    _ => -3.0 * PI_OVER_4,
                };
            }

            return match m {
                0 => 0.0,
                1 => -0.0,
                2 => PI_HIGH,
                _ => -PI_HIGH,
            };
        }

        if iy == 0x7ff00000 {
            return if hy < 0 {
                -PI_OVER_2_HIGH
            } else {
                PI_OVER_2_HIGH
            };
        }

        let k = (iy - ix) >> 20;
        let z = if k > 60 {
            // |y/x| over 2^60.
            m &= 1;
            PI_OVER_2_HIGH + (0.5 * PI_LOW)
        } else if hx < 0 && k < -60 {
            0.0
        } else {
            Self::atan(fabs(y / x))
        };

        match m {
            0 => z,
            1 => -z,
            2 => PI_HIGH - (z - PI_LOW),
            _ => (z - PI_LOW) - PI_HIGH,
        }
    }

    /// The arc sine; of a number past one either way, NaN.
    pub fn asin(x: f64) -> f64 {
        let hx = high(x);
        let ix = hx & 0x7fffffff;
        if ix >= 0x3ff00000 {
            if ix == 0x3ff00000 && low(x) == 0 {
                return (x * PI_OVER_2_HIGH) + (x * PI_OVER_2_LOW);
            }

            return NAN;
        }

        let mut t: f64;
        let mut p: f64;
        let mut q: f64;
        let mut w: f64;
        if ix < 0x3fe00000 {
            // Under a half; under 2^-27 the arc is the number.
            if ix < 0x3e400000 {
                return x;
            }

            t = x * x;
            p = t * (PS0 + (t * (PS1 + (t * (PS2 + (t * (PS3 + (t * (PS4 + (t * PS5))))))))));
            q = 1.0 + (t * (QS1 + (t * (QS2 + (t * (QS3 + (t * QS4)))))));
            w = p / q;
            return x + (x * w);
        }

        w = 1.0 - fabs(x);
        t = w * 0.5;
        p = t * (PS0 + (t * (PS1 + (t * (PS2 + (t * (PS3 + (t * (PS4 + (t * PS5))))))))));
        q = 1.0 + (t * (QS1 + (t * (QS2 + (t * (QS3 + (t * QS4)))))));
        let s = SimMath::sqrt(t);
        if ix >= 0x3FEF3333 {
            // Over 0.975.
            w = p / q;
            t = PI_OVER_2_HIGH - ((2.0 * (s + (s * w))) - PI_OVER_2_LOW);
        } else {
            w = clear_low(s);
            let c = (t - (w * w)) / (s + w);
            let r = p / q;
            p = (2.0 * s * r) - (PI_OVER_2_LOW - (2.0 * c));
            q = PI_OVER_4 - (2.0 * w);
            t = PI_OVER_4 - (p - q);
        }

        if hx > 0 {
            t
        } else {
            -t
        }
    }

    /// A number to a power, as C99's pow has every case: anything to the power nothing
    /// is one, one to any power is one, a negative number to a power not whole is NaN.
    pub fn pow(x: f64, y: f64) -> f64 {
        let hx = high(x);
        let lx = low(x);
        let hy = high(y);
        let ly = low(y);
        let mut ix = hx & 0x7fffffff;
        let iy = hy & 0x7fffffff;
        if iy == 0 && ly == 0 {
            return 1.0;
        }

        if hx == 0x3ff00000 && lx == 0 {
            return 1.0;
        }

        if x.is_nan() || y.is_nan() {
            return NAN;
        }

        // Whether y is whole, where x is negative: 0 not, 1 odd, 2 even.
        let mut whole = 0;
        if hx < 0 {
            if iy >= 0x43400000 {
                whole = 2;
            } else if iy >= 0x3ff00000 {
                let place = (iy >> 20) - 0x3ff;
                if place > 20 {
                    let top = ly >> (52 - place);
                    if (top << (52 - place)) == ly {
                        whole = 2 - (top & 1) as i32;
                    }
                } else if ly == 0 {
                    let top = iy >> (20 - place);
                    if (top << (20 - place)) == iy {
                        whole = 2 - (top & 1);
                    }
                }
            }
        }

        if ly == 0 {
            if iy == 0x7ff00000 {
                if ix == 0x3ff00000 && lx == 0 {
                    return 1.0;
                }

                if ix >= 0x3ff00000 {
                    return if hy >= 0 { y } else { 0.0 };
                }

                return if hy < 0 { -y } else { 0.0 };
            }

            if iy == 0x3ff00000 {
                return if hy < 0 { 1.0 / x } else { x };
            }

            if hy == 0x40000000 {
                return x * x;
            }

            if hy == 0x3fe00000 && hx >= 0 {
                return SimMath::sqrt(x);
            }
        }

        let mut ax = fabs(x);
        let mut z: f64;
        if lx == 0 && (ix == 0x7ff00000 || ix == 0 || ix == 0x3ff00000) {
            // x is nothing, infinite or one, either sign.
            z = ax;
            if hy < 0 {
                z = 1.0 / z;
            }

            if hx < 0 {
                if ix == 0x3ff00000 && whole == 0 {
                    return NAN;
                }

                if whole == 1 {
                    z = -z;
                }
            }

            return z;
        }

        if hx < 0 && whole == 0 {
            return NAN;
        }

        let sign = if hx < 0 && whole == 1 { -1.0 } else { 1.0 };
        let mut t: f64;
        let mut t1: f64;
        let t2: f64;
        let mut u: f64;
        let mut v: f64;
        let w: f64;
        let mut r: f64;
        let mut n: i32;
        let mut j: i32;
        let mut k: i32;
        if iy > 0x41e00000 {
            // |y| over 2^31.
            if iy > 0x43f00000 {
                if ix <= 0x3fefffff {
                    return if hy < 0 { f64::INFINITY } else { 0.0 };
                }

                if ix >= 0x3ff00000 {
                    return if hy > 0 { f64::INFINITY } else { 0.0 };
                }
            }

            if ix < 0x3fefffff {
                return if hy < 0 {
                    sign * f64::INFINITY
                } else {
                    sign * 0.0
                };
            }

            if ix > 0x3ff00000 {
                return if hy > 0 {
                    sign * f64::INFINITY
                } else {
                    sign * 0.0
                };
            }

            // x within 2^-20 of one: its logarithm from x − x²/2 + x³/3 − x⁴/4. t has
            // thirty-two bits at most, so its product with INV_LN2_HIGH is exact.
            t = ax - 1.0;
            let wl = (t * t) * (0.5 - (t * (0.3333333333333333333333 - (t * 0.25))));
            u = INV_LN2_HIGH * t;
            v = (t * INV_LN2_LOW) - (wl * INV_LN2);
            t1 = clear_low(u + v);
            t2 = v - (t1 - u);
        } else {
            n = 0;
            if ix < 0x00100000 {
                ax *= TWO53;
                n -= 53;
                ix = high(ax);
            }

            n += (ix >> 20) - 0x3ff;
            j = ix & 0x000fffff;
            ix = j | 0x3ff00000;
            if j <= 0x3988E {
                // Under √(3/2).
                k = 0;
            } else if j < 0xBB67A {
                // Under √3.
                k = 1;
            } else {
                k = 0;
                n += 1;
                ix -= 0x00100000;
            }

            ax = from_words(ix, low(ax));
            let bp = if k == 0 { 1.0 } else { 1.5 };

            // ss = s_high + s_low = (x − 1)/(x + 1), or (x − 1.5)/(x + 1.5).
            u = ax - bp;
            v = 1.0 / (ax + bp);
            let ss = u * v;
            let s_high = clear_low(ss);
            let mut t_high = from_words(((ix >> 1) | 0x20000000) + 0x00080000 + (k << 18), 0);
            let mut t_low = ax - (t_high - bp);
            let s_low = v * ((u - (s_high * t_high)) - (s_high * t_low));

            // The logarithm of ax.
            let mut s2 = ss * ss;
            r = s2 * s2 * (L1 + (s2 * (L2 + (s2 * (L3 + (s2 * (L4 + (s2 * (L5 + (s2 * L6))))))))));
            r += s_low * (s_high + ss);
            s2 = s_high * s_high;
            t_high = clear_low(3.0 + s2 + r);
            t_low = r - ((t_high - 3.0) - s2);
            u = s_high * t_high;
            v = (s_low * t_high) + (t_low * ss);
            let p_high = clear_low(u + v);
            let p_low = v - (p_high - u);
            let z_high = CP_HIGH * p_high;
            let z_low = (CP_LOW * p_high) + (p_low * CP) + (if k == 0 { 0.0 } else { DP_LOW });

            // log2(ax) = n + dp_high + z_high + z_low.
            let dp_high = if k == 0 { 0.0 } else { DP_HIGH };
            t = n as f64;
            t1 = clear_low(((z_high + z_low) + dp_high) + t);
            t2 = z_low - (((t1 - t) - dp_high) - z_high);
        }

        // y in two parts, times t1 + t2.
        let y1 = clear_low(y);
        let low_part = ((y - y1) * t1) + (y * t2);
        let mut high_part = y1 * t1;
        z = low_part + high_part;
        j = high(z);
        let i = low(z);
        if j >= 0x40900000 {
            // 1024 and over: past the greatest double.
            if j != 0x40900000 || i != 0 {
                return sign * f64::INFINITY;
            }

            if low_part + OVT > z - high_part {
                return sign * f64::INFINITY;
            }
        } else if (j & 0x7fffffff) >= 0x4090cc00 {
            // −1075 and under: nothing.
            if j != 0xc090cc00_u32 as i32 || i != 0 {
                return sign * 0.0;
            }

            if low_part <= z - high_part {
                return sign * 0.0;
            }
        }

        // Two to the power high + low.
        let abs = j & 0x7fffffff;
        k = (abs >> 20) - 0x3ff;
        n = 0;
        if abs > 0x3fe00000 {
            n = j.wrapping_add(0x00100000 >> (k + 1));
            k = ((n & 0x7fffffff) >> 20) - 0x3ff;
            t = from_words(n & !(0x000fffff >> k), 0);
            n = ((n & 0x000fffff) | 0x00100000) >> (20 - k);
            if j < 0 {
                n = -n;
            }

            high_part -= t;
        }

        t = clear_low(low_part + high_part);
        u = t * LG2_HIGH;
        v = ((low_part - (t - high_part)) * LG2) + (t * LG2_LOW);
        z = u + v;
        w = v - (z - u);
        t = z * z;
        t1 = z - (t * (P1 + (t * (P2 + (t * (P3 + (t * (P4 + (t * P5)))))))));
        r = ((z * t1) / (t1 - 2.0)) - (w + (z * w));
        z = 1.0 - (r - z);
        j = high(z).wrapping_add(n.wrapping_shl(20));
        z = if (j >> 20) <= 0 {
            scalbn(z, n)
        } else {
            from_words(j, low(z))
        };
        sign * z
    }
}

/// The sine of x + y, both small: x within π/4, y its tail.
fn kernel_sin(x: f64, y: f64, tail: bool) -> f64 {
    let z = x * x;
    let v = z * x;
    let r = S2 + (z * (S3 + (z * (S4 + (z * (S5 + (z * S6)))))));
    if !tail {
        return x + (v * (S1 + (z * r)));
    }

    x - (((z * ((0.5 * y) - (v * r))) - y) - (v * S1))
}

/// The cosine of x + y, both small.
fn kernel_cos(x: f64, y: f64) -> f64 {
    let z = x * x;
    let mut w = z * z;
    let r = (z * (C1 + (z * (C2 + (z * C3))))) + ((w * w) * (C4 + (z * (C5 + (z * C6)))));
    let hz = 0.5 * z;
    w = 1.0 - hz;
    w + (((1.0 - w) - hz) + ((z * r) - (x * y)))
}

/// The tangent of x + y, both small, for iy 1; for iy −1, −1 over it.
fn kernel_tan(x: f64, y: f64, iy: i32) -> f64 {
    let mut x = x;
    let mut y = y;
    let hx = high(x);
    let ix = hx & 0x7fffffff;
    let mut z: f64;
    let mut w: f64;
    let mut v: f64;
    let mut r: f64;
    let mut s: f64;
    if ix < 0x3e300000 {
        // Under 2^-28.
        if ix == 0 && low(x) == 0 && iy == -1 {
            return 1.0 / fabs(x);
        }

        if iy == 1 {
            return x;
        }

        w = x + y;
        z = clear_low(w);
        v = y - (z - x);
        let a = -1.0 / w;
        let t = clear_low(a);
        s = 1.0 + (t * z);
        return t + (a * (s + (t * v)));
    }

    let big = ix >= 0x3FE59428;
    if big {
        // 0.6744 and over: from π/4 − x.
        if hx < 0 {
            x = -x;
            y = -y;
        }

        z = PI_OVER_4 - x;
        w = PI_OVER_4_LOW - y;
        x = z + w;
        y = 0.0;
    }

    z = x * x;
    w = z * z;
    r = T1 + (w * (T3 + (w * (T5 + (w * (T7 + (w * (T9 + (w * T11)))))))));
    v = z * (T2 + (w * (T4 + (w * (T6 + (w * (T8 + (w * (T10 + (w * T12))))))))));
    s = z * x;
    r = y + (z * ((s * (r + v)) + y));
    r += T0 * s;
    w = x + r;
    if big {
        v = iy as f64;
        return (1 - ((hx >> 30) & 2)) as f64 * (v - (2.0 * (x - (((w * w) / (w + v)) - r))));
    }

    if iy == 1 {
        return w;
    }

    // −1 over x + r, to the last place.
    z = clear_low(w);
    v = r - (z - x);
    let a = -1.0 / w;
    let t = clear_low(a);
    s = 1.0 + (t * z);
    t + (a * (s + (t * v)))
}

/// An angle past π/4 as a count of quarter turns and what is left of it within π/4,
/// in two parts: the count's last three bits and its sign are given.
fn rem_pi_over_2(x: f64) -> (i32, f64, f64) {
    let hx = high(x);
    let ix = hx & 0x7fffffff;
    if ix < 0x413921fb {
        // Under 2^20 quarter turns: π/2 in parts, as many as the cancellation asks.
        let fn_ = ((x * INV_PI_OVER_2) + ROUNDER) - ROUNDER;
        let n = fn_ as i32;
        let mut r = x - (fn_ * PI_OVER_2_A);
        let mut w = fn_ * PI_OVER_2_A_TAIL;
        let j = ix >> 20;
        let mut y0 = r - w;
        let mut i = j - ((high(y0) >> 20) & 0x7ff);
        if i > 16 {
            let mut t = r;
            w = fn_ * PI_OVER_2_B;
            r = t - w;
            w = (fn_ * PI_OVER_2_B_TAIL) - ((t - r) - w);
            y0 = r - w;
            i = j - ((high(y0) >> 20) & 0x7ff);
            if i > 49 {
                t = r;
                w = fn_ * PI_OVER_2_C;
                r = t - w;
                w = (fn_ * PI_OVER_2_C_TAIL) - ((t - r) - w);
                y0 = r - w;
            }
        }

        let y1 = (r - y0) - w;
        return (n, y0, y1);
    }

    // |x| as three numbers of twenty-four bits, the first whole.
    let e0 = (ix >> 20) - 1046;
    let mut z = from_words(ix - (e0 << 20), low(x));
    let mut tx = [0.0f64; 3];
    for part in tx.iter_mut().take(2) {
        *part = (z as i32) as f64;
        z = (z - *part) * TWO24;
    }

    tx[2] = z;
    let mut nx = 3usize;
    while tx[nx - 1] == 0.0 {
        nx -= 1;
    }

    let (turns, ty0, ty1) = kernel_rem_pi_over_2(&tx, nx, e0);
    if hx < 0 {
        return (-turns, -ty0, -ty1);
    }

    (turns, ty0, ty1)
}

/// Payne and Hanek's reduction: x, as nx numbers of twenty-four bits scaled by 2^e0,
/// times as much of 2/π as its size asks, the whole quarter turns dropped.
fn kernel_rem_pi_over_2(x: &[f64], nx: usize, e0: i32) -> (i32, f64, f64) {
    const JK: i32 = 4;
    let mut iq = [0i32; 20];
    let mut f = [0.0f64; 20];
    let mut fq = [0.0f64; 20];
    let mut q = [0.0f64; 20];
    let jx = nx as i32 - 1;
    let mut jv = (e0 - 3) / 24;
    if jv < 0 {
        jv = 0;
    }

    let mut q0 = e0 - (24 * (jv + 1));
    let mut j = jv - jx;
    let m = jx + JK;
    let mut fw: f64;
    for i in 0..=m {
        f[i as usize] = if j < 0 {
            0.0
        } else {
            TWO_OVER_PI[j as usize] as f64
        };
        j += 1;
    }

    for i in 0..=JK {
        fw = 0.0;
        for j in 0..=jx {
            fw += x[j as usize] * f[(jx + i - j) as usize];
        }

        q[i as usize] = fw;
    }

    let mut jz = JK;
    let mut z: f64;
    let mut n: i32;
    let mut ih: i32;
    loop {
        // q into whole numbers of twenty-four bits, the last first.
        z = q[jz as usize];
        let mut i = 0usize;
        let mut at = jz;
        while at > 0 {
            fw = ((TWO_M24 * z) as i32) as f64;
            iq[i] = (z - (TWO24 * fw)) as i32;
            z = q[(at - 1) as usize] + fw;
            i += 1;
            at -= 1;
        }

        z = scalbn(z, q0);
        z -= 8.0 * SimMath::floor(z * 0.125);
        n = z as i32;
        z -= n as f64;
        ih = 0;
        let last = (jz - 1) as usize;
        if q0 > 0 {
            let i = iq[last] >> (24 - q0);
            n += i;
            iq[last] -= i << (24 - q0);
            ih = iq[last] >> (23 - q0);
        } else if q0 == 0 {
            ih = iq[last] >> 23;
        } else if z >= 0.5 {
            ih = 2;
        }

        if ih > 0 {
            // Over a half: one more turn, and what is left taken from one.
            n += 1;
            let mut carry = 0;
            for part in iq.iter_mut().take(jz as usize) {
                let value = *part;
                if carry == 0 {
                    if value != 0 {
                        carry = 1;
                        *part = 0x1000000 - value;
                    }
                } else {
                    *part = 0xffffff - value;
                }
            }

            if q0 == 1 {
                iq[last] &= 0x7fffff;
            } else if q0 == 2 {
                iq[last] &= 0x3fffff;
            }

            if ih == 2 {
                z = 1.0 - z;
                if carry != 0 {
                    z -= scalbn(1.0, q0);
                }
            }
        }

        if z != 0.0 {
            break;
        }

        let mut any = 0;
        let mut i = jz - 1;
        while i >= JK {
            any |= iq[i as usize];
            i -= 1;
        }

        if any != 0 {
            break;
        }

        // Everything cancelled: more of 2/π.
        let mut more = 1;
        while iq[(JK - more) as usize] == 0 {
            more += 1;
        }

        for i in (jz + 1)..=(jz + more) {
            f[(jx + i) as usize] = TWO_OVER_PI[(jv + i) as usize] as f64;
            fw = 0.0;
            for j in 0..=jx {
                fw += x[j as usize] * f[(jx + i - j) as usize];
            }

            q[i as usize] = fw;
        }

        jz += more;
    }

    if z == 0.0 {
        jz -= 1;
        q0 -= 24;
        while iq[jz as usize] == 0 {
            jz -= 1;
            q0 -= 24;
        }
    } else {
        z = scalbn(z, -q0);
        if z >= TWO24 {
            fw = ((TWO_M24 * z) as i32) as f64;
            iq[jz as usize] = (z - (TWO24 * fw)) as i32;
            jz += 1;
            q0 += 24;
            iq[jz as usize] = fw as i32;
        } else {
            iq[jz as usize] = z as i32;
        }
    }

    fw = scalbn(1.0, q0);
    let mut i = jz;
    while i >= 0 {
        q[i as usize] = fw * iq[i as usize] as f64;
        fw *= TWO_M24;
        i -= 1;
    }

    i = jz;
    while i >= 0 {
        fw = 0.0;
        let mut k = 0;
        while k <= JK && k <= jz - i {
            fw += PI_OVER_2_PARTS[k as usize] * q[(i + k) as usize];
            k += 1;
        }

        fq[(jz - i) as usize] = fw;
        i -= 1;
    }

    fw = 0.0;
    i = jz;
    while i >= 0 {
        fw += fq[i as usize];
        i -= 1;
    }

    let y0 = if ih == 0 { fw } else { -fw };
    fw = fq[0] - fw;
    for value in fq.iter().take(jz as usize + 1).skip(1) {
        fw += *value;
    }

    let y1 = if ih == 0 { fw } else { -fw };
    (n & 7, y0, y1)
}

/// A number times two to a whole power, rounded once.
fn scalbn(x: f64, n: i32) -> f64 {
    let mut x = x;
    let mut n = n;
    if n > 1023 {
        x *= TWO_TO_1023;
        n -= 1023;
        if n > 1023 {
            x *= TWO_TO_1023;
            n -= 1023;
            if n > 1023 {
                n = 1023;
            }
        }
    } else if n < -1022 {
        // 2^-1022 × 2^53, so a number that ends under the least normal one is rounded once.
        x *= TWO_TO_MINUS_969;
        n += 1022 - 53;
        if n < -1022 {
            x *= TWO_TO_MINUS_969;
            n += 1022 - 53;
            if n < -1022 {
                n = -1022;
            }
        }
    }

    x * f64::from_bits(((0x3ff + n) as u64) << 52)
}

fn high(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

fn low(x: f64) -> u32 {
    x.to_bits() as u32
}

fn from_words(high: i32, low: u32) -> f64 {
    f64::from_bits(((high as u32 as u64) << 32) | low as u64)
}

/// A number with the low half of its bits cleared.
fn clear_low(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xFFFFFFFF00000000)
}

fn fabs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFFFFFFFFFFFFFF)
}
