//! Fixed Station test budgets, independent of the GPU backend and OS metrics provider.
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetClass {
    Desktop,
    X86,
    Mobile,
}

#[derive(Clone, Copy, Debug)]
pub struct TargetProfile {
    pub name: &'static str,
    pub class: TargetClass,
    pub render_fps: u32,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub process_mib: u64,
    pub pixel_bytes: u64,
    pub thermal_minutes: u32,
}

impl TargetProfile {
    /// Version one fixes both budgets before the first sample. Thirty FPS is always explicit.
    pub fn select(native: TargetClass, requested: Option<&str>) -> Option<Self> {
        use TargetClass::*;
        let (name, class, render_fps) = match requested.unwrap_or(match native {
            Desktop => "desktop-60",
            X86 => "x86-60",
            Mobile => "mobile-60",
        }) {
            "desktop-60" => ("desktop-60", Desktop, 60),
            "x86-60" => ("x86-60", X86, 60),
            "x86-30" => ("x86-30", X86, 30),
            "mobile-60" => ("mobile-60", Mobile, 60),
            "mobile-30" => ("mobile-30", Mobile, 30),
            _ => return None,
        };
        let (p95_ms, p99_ms) = if render_fps == 60 {
            (16.67, 33.33)
        } else {
            (33.33, 66.67)
        };
        Some(Self {
            name,
            class,
            render_fps,
            p95_ms,
            p99_ms,
            process_mib: match class {
                Desktop => 1024,
                X86 => 768,
                Mobile => 512,
            },
            pixel_bytes: 12 * 1024 * 1024,
            thermal_minutes: 60,
        })
    }

    /// Only the presentation host uses this interval. Simulation remains fixed at 60 Hz.
    pub fn frame_interval(self) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(self.render_fps))
    }
}

/// Pin the v1 thresholds, defaults and the cost of selecting the slower presentation rate.
#[test]
fn quality_budgets_are_explicit() {
    use TargetClass::*;
    for (class, mb) in [(Desktop, 1024), (X86, 768), (Mobile, 512)] {
        let p = TargetProfile::select(class, None).unwrap();
        assert_eq!((p.class, p.render_fps, p.process_mib), (class, 60, mb));
        assert_eq!((p.p95_ms, p.p99_ms), (16.67, 33.33));
        assert_eq!((p.pixel_bytes, p.thermal_minutes), (12 << 20, 60));
    }
    for name in ["x86-30", "mobile-30"] {
        let p = TargetProfile::select(Desktop, Some(name)).unwrap();
        assert_eq!((p.p95_ms, p.p99_ms), (33.33, 66.67));
        assert_eq!(p.frame_interval(), Duration::from_secs_f64(1. / 30.));
        assert_ne!(p.class, Desktop);
    }
    assert!(TargetProfile::select(X86, Some("auto")).is_none());
}
