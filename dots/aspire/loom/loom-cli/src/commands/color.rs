//! `loom color set`: overrides de rol en el motor de temas.

use crate::cli::{ColorCommand, TargetState, TargetsCommand};
use crate::commands::util::parse_color;
use crate::output::Out;
use loom_core::apply::{self, Options};
use loom_core::error::Result;
use loom_core::lookup;
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::json;

pub(crate) fn color_command(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    action: ColorCommand,
) -> Result<()> {
    let (role, color) = match action {
        ColorCommand::Set { role, color } => (role, color),
        ColorCommand::Templates => {
            let templates = apply::template_overrides()?;
            if out.json {
                return out.json(&json!(templates));
            }
            for (name, colors) in templates {
                let overrides = colors
                    .iter()
                    .enumerate()
                    .filter(|(_, color)| !color.is_empty())
                    .map(|(index, color)| format!("color{index}={color}"))
                    .collect::<Vec<_>>();
                out.data(format!(
                    "{name}: {}",
                    if overrides.is_empty() {
                        "heredado".into()
                    } else {
                        overrides.join(", ")
                    }
                ));
            }
            return Ok(());
        }
        ColorCommand::Template {
            output,
            index,
            color,
        } => {
            let color = color.as_deref().map(parse_color).transpose()?;
            apply::set_template_override(&output, index, color)?;
            return Ok(());
        }
        ColorCommand::Inspect { color } => {
            let c = parse_color(&color)?;
            let lch = c.to_oklch();
            let [h, s, l] = c.to_hsl();
            let harmonies = c.harmonies().map(|c| c.css_hex());
            let tones = c.tones().map(|c| c.css_hex());
            if out.json {
                return out.json(&json!({"hex":c.css_hex(),"rgb":[c.r,c.g,c.b],"hsl":[h,s,l],"oklch":[lch.l,lch.c,lch.h],"harmonies":harmonies,"tones":tones}));
            }
            out.data(format!(
                "{} · RGB {} {} {} · HSL {:.0}° {:.0}% {:.0}% · OKLCH {:.3} {:.3} {:.0}°",
                c.css_hex(),
                c.r,
                c.g,
                c.b,
                h,
                s * 100.0,
                l * 100.0,
                lch.l,
                lch.c,
                lch.h
            ));
            out.data(format!("Armonías: {}", harmonies.join(" ")));
            out.data(format!("Tonos: {}", tones.join(" ")));
            return Ok(());
        }
    };
    let color = parse_color(&color)?;
    apply::set_color_override(&role, color)?;

    let has_current = lookup::current(tinty, store).ok().flatten().is_some();
    let mut reapplied = false;
    if has_current {
        let options = Options {
            dry_run: false,
            record: false,
        };
        match apply::apply_current(tinty, options, store) {
            Ok(_) => reapplied = true,
            Err(error) => {
                out.warn(format!(
                    "override guardado, pero no se pudo reaplicar el tema: {error}"
                ));
                return Err(error);
            }
        }
    }

    if out.json {
        return out.json(&json!({
            "role": role,
            "color": color.css_hex(),
            "reapplied": reapplied,
        }));
    }
    out.info(format!("{role} = {}", color.css_hex()));
    if !reapplied {
        out.info("se aplicará al elegir un tema con `loom theme use`");
    }
    Ok(())
}

pub(crate) fn targets_command(out: &Out, action: TargetsCommand) -> Result<()> {
    if let TargetsCommand::Set { target, state } = action {
        apply::set_application_target(&target, matches!(state, TargetState::On))?;
    }
    let targets = apply::application_targets()?;
    if out.json {
        return out.json(&json!(targets));
    }
    for (name, enabled) in apply::ApplicationTargets::NAMES
        .into_iter()
        .zip(targets.values())
    {
        out.data(format!("{name}: {}", if enabled { "on" } else { "off" }));
    }
    Ok(())
}
