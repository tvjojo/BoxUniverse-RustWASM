//! Runtime animation property bindings (P2-B2).
//!
//! glTF animation only drives node TRS and morph weights. Browser code often
//! wants to animate material and light properties too (a pulsing emissive
//! cube, a fading light). This module maps a small, engine-owned property
//! vocabulary onto [`TrackPath::Property`] channels:
//!
//! | property | components | object |
//! |---|---|---|
//! | `position`, `scale` | 3 (`.x`/`.y`/`.z` = 1) | any |
//! | `rotation` (quaternion) | 4 | any |
//! | `weights` | morph target count | morphed meshes |
//! | `color` | 3 (`.r`/`.g`/`.b` = 1) | any |
//! | `emissive` | 3 (`.r`/`.g`/`.b` = 1) | meshes |
//! | `metallic`, `roughness`, `shininess` | 1 | meshes |
//! | `intensity`, `range` | 1 | lights |
//! | `visible` | 1 (`> 0.5` = visible) | any |
//!
//! The mixer treats a [`TrackPath::Property`] id as an opaque bucket, so two
//! clips that animate `color.r` on the same object blend together while an
//! unrelated `intensity` track stays independent.

use std::collections::HashMap;

use boxengine_core::TrackPath;

use crate::object_store::ObjectData;

/// Property vocabulary understood by the bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PropertyKind {
    Position,
    Scale,
    Color,
    Emissive,
    Intensity,
    Range,
    Metallic,
    Roughness,
    Shininess,
    Visible,
}

/// One concrete channel (`color.r`, `intensity`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PropertyBinding {
    pub(crate) kind: PropertyKind,
    /// `Some(0..=2)` for a single component, `None` for the whole value.
    pub(crate) component: Option<usize>,
}

/// Result of parsing one property name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParsedProperty {
    /// A whole transform, written through the existing TRS paths.
    Transform { path: TrackPath, components: usize },
    /// Morph weights; the component count comes from the object.
    Weights,
    /// A consumer-defined channel, interned by [`PropertyRegistry`].
    Channel {
        binding: PropertyBinding,
        components: usize,
    },
}

impl ParsedProperty {
    /// Component count when the property itself fixes it. `Weights` needs the
    /// morph-target count from the bound object.
    pub(crate) fn components(self) -> Option<usize> {
        match self {
            Self::Transform { components, .. } => Some(components),
            Self::Weights => None,
            Self::Channel { components, .. } => Some(components),
        }
    }
}

/// Parse a property name. Names are case-insensitive and trimmed; aliases
/// (`translation`, `colour`, `quaternion`) normalise to their canonical form.
pub(crate) fn parse_property(name: &str) -> Option<(String, ParsedProperty)> {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }

    let (base, suffix) = match lower.rsplit_once('.') {
        Some((base, suffix)) => (base, Some(suffix)),
        None => (lower.as_str(), None),
    };

    let required = |suffix: Option<&str>, accepted: &[&str]| -> Option<Option<usize>> {
        match suffix {
            None => Some(None),
            Some(value) => accepted
                .iter()
                .position(|candidate| *candidate == value)
                .map(Some),
        }
    };

    match base {
        "position" | "translation" => {
            let component = required(suffix, &["x", "y", "z"])?;
            match component {
                None => Some((
                    "position".to_string(),
                    ParsedProperty::Transform {
                        path: TrackPath::Translation,
                        components: 3,
                    },
                )),
                Some(index) => {
                    let suffix = ["x", "y", "z"][index];
                    Some((
                        format!("position.{suffix}"),
                        ParsedProperty::Channel {
                            binding: PropertyBinding {
                                kind: PropertyKind::Position,
                                component: Some(index),
                            },
                            components: 1,
                        },
                    ))
                }
            }
        }
        "scale" => {
            let component = required(suffix, &["x", "y", "z"])?;
            match component {
                None => Some((
                    "scale".to_string(),
                    ParsedProperty::Transform {
                        path: TrackPath::Scale,
                        components: 3,
                    },
                )),
                Some(index) => {
                    let suffix = ["x", "y", "z"][index];
                    Some((
                        format!("scale.{suffix}"),
                        ParsedProperty::Channel {
                            binding: PropertyBinding {
                                kind: PropertyKind::Scale,
                                component: Some(index),
                            },
                            components: 1,
                        },
                    ))
                }
            }
        }
        "rotation" | "quaternion" => {
            if suffix.is_some() {
                return None;
            }
            Some((
                "rotation".to_string(),
                ParsedProperty::Transform {
                    path: TrackPath::Rotation,
                    components: 4,
                },
            ))
        }
        "weights" => {
            if suffix.is_some() {
                return None;
            }
            Some(("weights".to_string(), ParsedProperty::Weights))
        }
        "color" | "colour" => {
            let component = required(suffix, &["r", "g", "b"])?;
            let (component, components, suffix) = match component {
                None => (None, 3, String::new()),
                Some(index) => (Some(index), 1, format!(".{}", ["r", "g", "b"][index])),
            };
            Some((
                format!("color{suffix}"),
                ParsedProperty::Channel {
                    binding: PropertyBinding {
                        kind: PropertyKind::Color,
                        component,
                    },
                    components,
                },
            ))
        }
        "emissive" => {
            let component = required(suffix, &["r", "g", "b"])?;
            let (component, components, suffix) = match component {
                None => (None, 3, String::new()),
                Some(index) => (Some(index), 1, format!(".{}", ["r", "g", "b"][index])),
            };
            Some((
                format!("emissive{suffix}"),
                ParsedProperty::Channel {
                    binding: PropertyBinding {
                        kind: PropertyKind::Emissive,
                        component,
                    },
                    components,
                },
            ))
        }
        "intensity" => scalar("intensity", PropertyKind::Intensity, suffix),
        "range" => scalar("range", PropertyKind::Range, suffix),
        "metallic" => scalar("metallic", PropertyKind::Metallic, suffix),
        "roughness" => scalar("roughness", PropertyKind::Roughness, suffix),
        "shininess" => scalar("shininess", PropertyKind::Shininess, suffix),
        "visible" => scalar("visible", PropertyKind::Visible, suffix),
        _ => None,
    }
}

fn scalar(
    name: &str,
    kind: PropertyKind,
    suffix: Option<&str>,
) -> Option<(String, ParsedProperty)> {
    if suffix.is_some() {
        return None;
    }
    Some((
        name.to_string(),
        ParsedProperty::Channel {
            binding: PropertyBinding {
                kind,
                component: None,
            },
            components: 1,
        },
    ))
}

/// Interned channel ids. Ids are stable for the lifetime of the engine so a
/// running action keeps blending into the same bucket.
#[derive(Debug, Default)]
pub(crate) struct PropertyRegistry {
    ids: HashMap<String, u16>,
    bindings: Vec<PropertyBinding>,
}

impl PropertyRegistry {
    pub(crate) fn intern(&mut self, key: &str, binding: PropertyBinding) -> Option<u16> {
        if let Some(&id) = self.ids.get(key) {
            return Some(id);
        }
        if self.bindings.len() >= u16::MAX as usize {
            return None;
        }
        let id = self.bindings.len() as u16;
        self.bindings.push(binding);
        self.ids.insert(key.to_string(), id);
        Some(id)
    }

    pub(crate) fn get(&self, id: u16) -> Option<PropertyBinding> {
        self.bindings.get(id as usize).copied()
    }

    pub(crate) fn len(&self) -> usize {
        self.bindings.len()
    }
}

/// Can this object be driven by `binding`?
pub(crate) fn supports(object: &ObjectData, binding: PropertyBinding) -> bool {
    match binding.kind {
        PropertyKind::Intensity | PropertyKind::Range => object.light.is_some(),
        PropertyKind::Emissive
        | PropertyKind::Metallic
        | PropertyKind::Roughness
        | PropertyKind::Shininess => object.light.is_none(),
        PropertyKind::Position | PropertyKind::Scale | PropertyKind::Color | PropertyKind::Visible => {
            true
        }
    }
}

/// Apply a non-transform channel to an object. Graph-backed channels
/// (`position` / `scale` / `visible`) are handled by the caller.
///
/// Returns `false` when the channel does not belong to this object kind.
pub(crate) fn apply_object_property(
    object: &mut ObjectData,
    binding: PropertyBinding,
    value: &[f32],
) -> bool {
    if !supports(object, binding) {
        return false;
    }
    let finite = |index: usize| value.get(index).copied().filter(|v| v.is_finite());
    let Some(first) = finite(0) else {
        return false;
    };

    match binding.kind {
        PropertyKind::Color => match binding.component {
            Some(index) => {
                object.color[index] = first;
                true
            }
            None => {
                let Some(green) = finite(1) else { return false };
                let Some(blue) = finite(2) else { return false };
                object.color[0] = first;
                object.color[1] = green;
                object.color[2] = blue;
                true
            }
        },
        PropertyKind::Emissive => match binding.component {
            Some(index) => {
                object.material.emissive[index] = first.max(0.0);
                true
            }
            None => {
                let Some(green) = finite(1) else { return false };
                let Some(blue) = finite(2) else { return false };
                object.material.emissive = [first.max(0.0), green.max(0.0), blue.max(0.0)];
                true
            }
        },
        PropertyKind::Intensity => {
            if let Some(light) = object.light.as_mut() {
                light.intensity = first.max(0.0);
                true
            } else {
                false
            }
        }
        PropertyKind::Range => {
            if let Some(light) = object.light.as_mut() {
                light.range = first.max(0.0);
                true
            } else {
                false
            }
        }
        PropertyKind::Metallic => {
            object.material.metallic = first.clamp(0.0, 1.0);
            true
        }
        PropertyKind::Roughness => {
            object.material.roughness = first.clamp(0.0, 1.0);
            true
        }
        PropertyKind::Shininess => {
            object.material.shininess = first.clamp(1.0, 512.0);
            true
        }
        // Handled by the caller because they live on the scene graph.
        PropertyKind::Position | PropertyKind::Scale | PropertyKind::Visible => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object_store::{LightKind, LightSpec, ObjectStore};

    fn mesh_store() -> ObjectStore {
        let mut store = ObjectStore::new();
        store.create("cube", "cube", [0.5, 0.5, 0.5, 1.0]);
        store
    }

    fn light_store() -> ObjectStore {
        let mut store = ObjectStore::new();
        store.create_light(
            "lamp",
            LightSpec {
                kind: LightKind::Point,
                intensity: 2.0,
                range: 10.0,
                ..LightSpec::default()
            },
            [1.0, 0.8, 0.6, 1.0],
        );
        store
    }

    #[test]
    fn parses_transforms_and_aliases() {
        assert_eq!(
            parse_property("position").unwrap().1,
            ParsedProperty::Transform {
                path: TrackPath::Translation,
                components: 3
            }
        );
        assert_eq!(
            parse_property(" Quaternion ").unwrap().1,
            ParsedProperty::Transform {
                path: TrackPath::Rotation,
                components: 4
            }
        );
        assert_eq!(
            parse_property("scale").unwrap().1,
            ParsedProperty::Transform {
                path: TrackPath::Scale,
                components: 3
            }
        );
        assert_eq!(parse_property("weights").unwrap().1, ParsedProperty::Weights);
        assert_eq!(parse_property("translation").unwrap().0, "position");
        assert_eq!(parse_property("position.Y").unwrap().0, "position.y");
        assert!(parse_property("").is_none());
        assert!(parse_property("rotation.x").is_none());
        assert!(parse_property("weights.x").is_none());
        assert!(parse_property("bogus").is_none());
    }

    #[test]
    fn parses_channel_components() {
        let (key, parsed) = parse_property("Color.R").unwrap();
        assert_eq!(key, "color.r");
        assert_eq!(
            parsed,
            ParsedProperty::Channel {
                binding: PropertyBinding {
                    kind: PropertyKind::Color,
                    component: Some(0)
                },
                components: 1
            }
        );

        let (key, parsed) = parse_property("emissive").unwrap();
        assert_eq!(key, "emissive");
        assert_eq!(
            parsed.components(),
            Some(3),
            "whole emissive is an RGB triple"
        );

        let (key, parsed) = parse_property("intensity").unwrap();
        assert_eq!(key, "intensity");
        assert_eq!(parsed.components(), Some(1));

        assert!(parse_property("color.x").is_none(), "colour uses rgb suffixes");
        assert!(parse_property("intensity.r").is_none());
    }

    #[test]
    fn registry_reuses_ids_and_rejects_overflow() {
        let mut registry = PropertyRegistry::default();
        let binding = PropertyBinding {
            kind: PropertyKind::Color,
            component: Some(1),
        };
        let first = registry.intern("color.g", binding).unwrap();
        let again = registry.intern("color.g", binding).unwrap();
        assert_eq!(first, again);
        assert_eq!(registry.get(first), Some(binding));
        assert_eq!(registry.len(), 1);

        // Defensive cap: a pathological number of distinct strings must not
        // wrap the u16 id back to zero.
        registry
            .bindings
            .resize(u16::MAX as usize, binding);
        assert!(registry.intern("new", binding).is_none());
    }

    #[test]
    fn applies_colour_and_emissive_channels() {
        let mut store = mesh_store();
        let object = store.get_mut("cube").unwrap();
        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Color,
                component: Some(1)
            },
            &[0.25]
        ));
        assert_eq!(object.color, [0.5, 0.25, 0.5, 1.0]);

        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Color,
                component: None
            },
            &[0.1, 0.2, 0.3]
        ));
        assert_eq!(object.color, [0.1, 0.2, 0.3, 1.0], "alpha is preserved");

        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Emissive,
                component: None
            },
            &[0.4, -1.0, 0.6]
        ));
        assert_eq!(object.material.emissive, [0.4, 0.0, 0.6]);
    }

    #[test]
    fn clamps_material_channels_and_rejects_light_materials() {
        let mut store = mesh_store();
        let object = store.get_mut("cube").unwrap();
        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Roughness,
                component: None
            },
            &[2.0]
        ));
        assert_eq!(object.material.roughness, 1.0);
        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Shininess,
                component: None
            },
            &[0.0]
        ));
        assert_eq!(object.material.shininess, 1.0);
        assert!(!apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Intensity,
                component: None
            },
            &[1.0]
        ));
    }

    #[test]
    fn light_channels_only_apply_to_lights() {
        let mut store = light_store();
        let object = store.get_mut("lamp").unwrap();
        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Intensity,
                component: None
            },
            &[3.5]
        ));
        assert!(apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Range,
                component: None
            },
            &[-2.0]
        ));
        let spec = object.light.unwrap();
        assert_eq!(spec.intensity, 3.5);
        assert_eq!(spec.range, 0.0, "range is clamped at zero");
        assert!(!apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Metallic,
                component: None
            },
            &[0.5]
        ));
    }

    #[test]
    fn non_finite_values_are_ignored() {
        let mut store = mesh_store();
        let before = store.color_of("cube");
        let object = store.get_mut("cube").unwrap();
        assert!(!apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Color,
                component: None
            },
            &[f32::NAN, 0.0, 0.0]
        ));
        assert_eq!(object.color, before);
        assert!(!apply_object_property(
            object,
            PropertyBinding {
                kind: PropertyKind::Color,
                component: None
            },
            &[0.5]
        ));
    }
}
