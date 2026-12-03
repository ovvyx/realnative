//! `realnative identity <ios.json> <android.json>`: compares element frames dumped by the iOS and
//! Android layout-identity UI tests (points vs dp) — the cross-platform identity check of ADR-0009.
//!
//! Horizontal positions are compared relative to the first element. Vertical positions are compared
//! as the distance from the previous element (in iOS order): Compose lays out in whole pixels, so a
//! 22-dp text line at 2.625x is 58 px instead of 57.75 and absolute positions drift by a fraction of
//! a pixel per row down a long column, while every gap stays the same. Text elements are compared by left edge and
//! vertical centre (iOS reports the glyph box centred in the line box, Android the line box).
//! Interactive elements are compared by centre, and by size where both platforms report at least the
//! 48-pt touch target: below that, iOS reports the touch area (the control's frame is its touch
//! area there), Android the visible box. Containers labelled `box:..` (`.accessibility_label("box:..")`)
//! are compared by left edge, width and height: their size is the layout under test.
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize, Debug, Clone)]
pub struct Frame {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub button: bool,
}

fn load(p: &Path) -> Result<Vec<Frame>> {
    let text = std::fs::read_to_string(p).with_context(|| p.display().to_string())?;
    serde_json::from_str(&text)
        .with_context(|| format!("{}: expected a JSON array of frames", p.display()))
}

/// Minimum touch target (pt = dp) on both platforms.
const TOUCH: f64 = 48.0;

/// Returns human-readable differences larger than `tolerance` (points = dp).
pub fn compare(ios: &[Frame], android: &[Frame], tolerance: f64) -> Result<Vec<String>> {
    let (Some(i0), Some(a0)) = (ios.first(), android.first()) else {
        bail!("no frames to compare");
    };
    let mut problems = vec![];
    let cy = |f: &Frame| f.y + f.h / 2.0;
    // The visible area ends at a different place on each device (safe areas differ), so an element
    // missing on one platform is a difference only if it lies within that platform's dump, i.e. above
    // its lowest element (relative to the first element).
    let bottom = |fs: &[Frame], o: &Frame| fs.iter().map(|f| f.y + f.h - o.y).fold(0.0, f64::max);
    let (ios_end, android_end) = (bottom(ios, i0), bottom(android, a0));
    // Previous element present on both platforms: (iOS, Android).
    let mut prev: Option<(&Frame, &Frame)> = None;
    for i in ios {
        let Some(a) = android.iter().find(|a| a.label == i.label) else {
            if i.y + i.h - i0.y <= android_end {
                problems.push(format!("`{}`: missing on Android", i.label));
            }
            continue;
        };
        let mut check = |what: &str, iv: f64, av: f64| {
            if (iv - av).abs() > tolerance {
                problems.push(format!(
                    "`{}` {what}: iOS {iv:.2} vs Android {av:.2}",
                    i.label
                ));
            }
        };
        let (pi, pa) = prev.unwrap_or((i0, a0));
        let what = format!("centre y after `{}`", pi.label);
        check(&what, cy(i) - cy(pi), cy(a) - cy(pa));
        if i.button || a.button {
            check("centre x", i.x + i.w / 2.0 - i0.x, a.x + a.w / 2.0 - a0.x);
            if i.w >= TOUCH && a.w >= TOUCH {
                check("width", i.w, a.w);
            }
            if i.h >= TOUCH && a.h >= TOUCH {
                check("height", i.h, a.h);
            }
        } else if i.label.starts_with("box:") {
            check("x", i.x - i0.x, a.x - a0.x);
            check("width", i.w, a.w);
            check("height", i.h, a.h);
        } else {
            check("x", i.x - i0.x, a.x - a0.x);
        }
        prev = Some((i, a));
    }
    for a in android {
        if !ios.iter().any(|i| i.label == a.label) && a.y + a.h - a0.y <= ios_end {
            problems.push(format!("`{}`: missing on iOS", a.label));
        }
    }
    Ok(problems)
}

pub fn run(ios: &Path, android: &Path, tolerance: f64) -> Result<()> {
    let (i, a) = (load(ios)?, load(android)?);
    let problems = compare(&i, &a, tolerance)?;
    if problems.is_empty() {
        println!("identical: {} element(s) within {tolerance} pt/dp", i.len());
        Ok(())
    } else {
        for p in &problems {
            eprintln!("differs: {p}");
        }
        bail!("{} difference(s) above {tolerance} pt/dp", problems.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(label: &str, x: f64, y: f64, w: f64, h: f64, button: bool) -> Frame {
        Frame {
            label: label.into(),
            x,
            y,
            w,
            h,
            button,
        }
    }

    #[test]
    fn boxes_are_compared_by_size() {
        let ios = [f("t", 16.0, 40.0, 100.0, 20.0, false), f("box:card", 16.0, 70.0, 328.0, 80.0, false)];
        let same = [f("t", 16.0, 40.0, 100.0, 20.0, false), f("box:card", 16.0, 70.0, 328.0, 80.0, false)];
        assert!(compare(&ios, &same, 0.5).unwrap().is_empty());
        // Narrower on Android (the card took its content's width): a difference.
        let narrow = [f("t", 16.0, 40.0, 100.0, 20.0, false), f("box:card", 16.0, 70.0, 290.0, 80.0, false)];
        let p = compare(&ios, &narrow, 0.5).unwrap();
        assert!(p.iter().any(|p| p.contains("width")), "{p:?}");
    }

    #[test]
    fn same_layout_with_different_origins_and_text_boxes() {
        // iOS: glyph box centred in the 30-pt line box; Android: the line box itself.
        let ios = [
            f("t", 16.0, 84.33, 291.0, 29.33, false),
            f("b", 16.0, 190.0, 328.0, 48.0, true),
        ];
        let and = [
            f("t", 16.0, 40.0, 328.0, 30.0, false),
            f("b", 16.0, 146.3, 328.0, 48.0, true),
        ];
        assert!(compare(&ios, &and, 0.5).unwrap().is_empty());
        let moved = [
            f("t", 16.0, 40.0, 328.0, 30.0, false),
            f("b", 16.0, 150.0, 300.0, 48.0, true),
        ];
        let p = compare(&ios, &moved, 0.5).unwrap();
        assert_eq!(p.len(), 3, "{p:?}"); // centre x (narrower), centre y, width
        // A 32-pt icon: iOS reports its 48-pt touch area, Android the visible 32 dp; same centre.
        let ios = [
            f("t", 16.0, 84.33, 291.0, 29.33, false),
            f("i", 300.0, 182.0, 48.0, 48.0, true),
        ];
        let and = [
            f("t", 16.0, 40.0, 328.0, 30.0, false),
            f("i", 308.0, 146.3, 32.0, 32.0, true),
        ];
        assert!(compare(&ios, &and, 0.5).unwrap().is_empty());
    }

    #[test]
    fn sub_pixel_drift_down_a_column_is_not_a_difference() {
        // 20 rows: 62 pt apart on iOS, 62.095 dp on Android (whole pixels): 1.9 dp apart at the end.
        let ios: Vec<_> = (0..20)
            .map(|k| {
                f(
                    &format!("r{k}"),
                    16.0,
                    100.0 + 62.0 * k as f64,
                    50.0,
                    18.0,
                    false,
                )
            })
            .collect();
        let and: Vec<_> = (0..20)
            .map(|k| {
                f(
                    &format!("r{k}"),
                    16.0,
                    60.0 + 62.095 * k as f64,
                    50.0,
                    22.0,
                    false,
                )
            })
            .collect();
        assert!(compare(&ios, &and, 0.5).unwrap().is_empty());
        // A wrong gap is still found, once, at the element after it.
        let mut gap = and.clone();
        gap.iter_mut().skip(5).for_each(|r| r.y += 4.0);
        let p = compare(&ios, &gap, 0.5).unwrap();
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("`r5` centre y after `r4`"));
        // Beyond the other platform's visible area: not a difference; within it: a difference.
        let shorter: Vec<_> = and[..18].to_vec();
        assert!(compare(&ios, &shorter, 0.5).unwrap().is_empty());
        let mut hole = and.clone();
        hole.remove(10);
        assert_eq!(compare(&ios, &hole, 0.5).unwrap().len(), 1);
    }
}
