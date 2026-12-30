//! Fixed frame contract. Attachment contents never implicitly survive a frame boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pass {
    Shadow,
    OpaqueCutout,
    Outline,
    Transparency,
    Grading,
    Upscale,
    Overlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attachment {
    ShadowDepth,
    Color,
    Depth,
    Normal,
    ObjectId,
    Surface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Rgba8Srgb,
    Bgra8Srgb,
    Depth32Float,
    Rgba8Unorm,
    R32Uint,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub role: Attachment,
    pub format: Format,
    pub size: (u32, u32),
    /// The caller supplies initialized contents for this frame.
    pub external: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ContractError {
    Empty,
    Order(Pass),
    Duplicate(Attachment),
    Size(Attachment),
    Format(Attachment),
    Missing(Pass, Attachment),
    Uninitialized(Pass, Attachment),
}

impl Pass {
    /// Logical reads followed by writes. Binding ShadowDepth enables shadow lookup.
    pub fn io(self, shadow_bound: bool) -> (&'static [Attachment], &'static [Attachment]) {
        use Attachment::*;
        match self {
            Self::Shadow => (&[], &[ShadowDepth]),
            Self::OpaqueCutout => (
                if shadow_bound { &[ShadowDepth] } else { &[] },
                &[Color, Depth, Normal, ObjectId],
            ),
            Self::Outline => (&[Color, Depth, Normal, ObjectId], &[Color]),
            Self::Transparency => (
                if shadow_bound {
                    &[Color, Depth, ShadowDepth]
                } else {
                    &[Color, Depth]
                },
                &[Color],
            ),
            Self::Grading => (&[Color], &[Color]),
            Self::Upscale => (&[Color], &[Surface]),
            Self::Overlay => (&[Surface], &[Surface]),
        }
    }
}

/// Validate one ordered frame using only the current bindings and earlier stores.
pub fn validate(
    passes: &[Pass],
    internal: (u32, u32),
    targets: impl IntoIterator<Item = Target>,
) -> Result<(), ContractError> {
    use Attachment::*;
    use ContractError as Error;
    if passes.is_empty() {
        return Err(Error::Empty);
    }
    let mut initialized = [None; Surface as usize + 1];
    for Target {
        role,
        format,
        size,
        external,
    } in targets
    {
        if initialized[role as usize].replace(external).is_some() {
            return Err(Error::Duplicate(role));
        }
        if size.0 == 0
            || size.1 == 0
            || (!matches!(role, ShadowDepth | Surface) && size != internal)
        {
            return Err(Error::Size(role));
        }
        let valid = match role {
            ShadowDepth | Depth => format == Format::Depth32Float,
            Color => format == Format::Rgba8Srgb,
            Normal => format == Format::Rgba8Unorm,
            ObjectId => format == Format::R32Uint,
            Surface => matches!(format, Format::Bgra8Srgb | Format::Rgba8Srgb),
        };
        if !valid {
            return Err(Error::Format(role));
        }
    }
    let mut previous = None;
    for &pass in passes {
        if previous.is_some_and(|last| last >= pass) {
            return Err(Error::Order(pass));
        }
        previous = Some(pass);
        let (reads, writes) = pass.io(initialized[ShadowDepth as usize].is_some());
        for &role in reads {
            if !initialized[role as usize].ok_or(Error::Missing(pass, role))? {
                return Err(Error::Uninitialized(pass, role));
            }
        }
        for &role in writes {
            *initialized[role as usize]
                .as_mut()
                .ok_or(Error::Missing(pass, role))? = true;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Attachment::*, ContractError as Error, Format::*, Pass::*, Target, validate};
    const SIZE: (u32, u32) = (320, 180);

    /// Build a fresh uninitialized binding set with independent shadow and presentation sizes.
    fn bindings() -> [Target; 6] {
        [
            (Color, Rgba8Srgb, SIZE),
            (Depth, Depth32Float, SIZE),
            (Normal, Rgba8Unorm, SIZE),
            (ObjectId, R32Uint, SIZE),
            (ShadowDepth, Depth32Float, (512, 512)),
            (Surface, Bgra8Srgb, (1280, 720)),
        ]
        .map(|(role, format, size)| Target {
            role,
            format,
            size,
            external: false,
        })
    }

    /// Optional stages can be removed or fed from explicitly imported contents.
    #[test]
    fn ordered_and_external() {
        let mut targets = bindings();
        validate(
            &[
                Shadow,
                OpaqueCutout,
                Outline,
                Transparency,
                Grading,
                Upscale,
                Overlay,
            ],
            SIZE,
            targets,
        )
        .unwrap();
        validate(&[OpaqueCutout], SIZE, targets[..4].iter().copied()).unwrap();
        assert_eq!(
            validate(&[OpaqueCutout], SIZE, targets),
            Err(Error::Uninitialized(OpaqueCutout, ShadowDepth))
        );
        targets[4].external = true;
        validate(&[OpaqueCutout, Upscale], SIZE, targets).unwrap();
        assert_eq!(
            validate(&[Upscale], SIZE, targets),
            Err(Error::Uninitialized(Upscale, Color))
        );
        targets[0].external = true;
        validate(&[Upscale, Overlay], SIZE, targets).unwrap();
        assert_eq!(
            validate(&[Overlay], SIZE, targets),
            Err(Error::Uninitialized(Overlay, Surface))
        );
    }

    /// Reject ambiguous scheduling and missing or incompatible storage before encoding.
    #[test]
    fn invalid_bindings_and_order() {
        let mut targets = bindings();
        let check = |passes| validate(passes, SIZE, targets);
        assert_eq!(check(&[]), Err(Error::Empty));
        assert_eq!(check(&[Shadow, Shadow]), Err(Error::Order(Shadow)));
        assert_eq!(
            check(&[Shadow, OpaqueCutout, Grading, Outline]),
            Err(Error::Order(Outline))
        );
        assert_eq!(
            validate(&[OpaqueCutout], SIZE, targets[..3].iter().copied()),
            Err(Error::Missing(OpaqueCutout, ObjectId))
        );
        assert_eq!(
            validate(&[Shadow], SIZE, [targets[4]; 2]),
            Err(Error::Duplicate(ShadowDepth))
        );
        targets[2].size = (640, 360);
        assert_eq!(
            validate(&[Shadow, OpaqueCutout], SIZE, targets),
            Err(Error::Size(Normal))
        );
        targets = bindings();
        targets[3].format = Rgba8Unorm;
        assert_eq!(
            validate(&[Shadow, OpaqueCutout], SIZE, targets),
            Err(Error::Format(ObjectId))
        );
    }
}
