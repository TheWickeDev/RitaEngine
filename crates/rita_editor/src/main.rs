//! Windows x64 developer editor. The Player does not depend on this binary.
#[cfg(all(windows, target_arch = "x86_64"))]
mod project;
#[cfg(all(windows, target_arch = "x86_64"))]
mod shell;
#[cfg(all(windows, target_arch = "x86_64"))]
mod viewport;

/// Parse explicit diagnostic options before handing a fully validated project to GPUI.
#[cfg(all(windows, target_arch = "x86_64"))]
fn main() -> anyhow::Result<()> {
    use rita_core::{
        identity::{AssetGuid, SceneEntityId},
        scene_asset::document::Repair,
    };
    let mut request = None;
    let mut action = None;
    let mut relink = None;
    let mut asset = None;
    let mut output = None;
    let mut repairs = Vec::new();
    let mut args = std::env::args_os().skip(1);
    let mut path = None;
    let mut backend = None;
    let mut check = false;
    let mut seconds = 0;
    let mut smoke = false;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .and_then(|s| s.into_string().ok())
                .ok_or_else(|| anyhow::anyhow!("missing value for {arg:?}"))
        };
        let mut id = || -> anyhow::Result<u128> {
            let s = value()?;
            anyhow::ensure!(
                s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()),
                "expected 32 hex digits"
            );
            Ok(u128::from_str_radix(&s, 16)?)
        };
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!(
                    "rita_editor [PROJECT.rita] [--check] [--backend vulkan|dx12] [--seconds N] [--smoke]\n  --save-as NEW.scene [--repair-parent OLD NEW] [--repair-material OLD NEW] [--relink-library KEY.material]\n  --prefabs | --add-prefab KEY.scene --save-as NEW.scene | --template-as NEW.scene | --flatten-as NEW.scene\n  --assets | --import MODEL.gltf | --relink GUID MODEL.glb | --instantiate GUID --save-as NEW.scene\n  --play-example | --play-case CASE.json\n  --session (JSON lines on stdin, in memory only)\n  --snapshot | --preview TX.json | --apply TX.json --save-as NEW.scene"
                );
                return Ok(());
            }
            Some(
                mode @ ("--snapshot" | "--session" | "--preview" | "--apply" | "--play-example"
                | "--play-case"),
            ) if action.is_none() => {
                if matches!(mode, "--preview" | "--apply" | "--play-case") {
                    request = Some(std::path::PathBuf::from(value()?));
                }
                action = Some(mode.to_owned());
            }
            Some(mode @ ("--assets" | "--import" | "--relink" | "--instantiate"))
                if action.is_none() =>
            {
                if mode == "--relink" {
                    relink = Some(format!("{:032x}", id()?))
                }
                if mode != "--assets" {
                    asset = Some(value()?)
                }
                action = Some(mode.to_owned());
            }
            Some(mode @ ("--prefabs" | "--add-prefab" | "--template-as" | "--flatten-as"))
                if action.is_none() =>
            {
                if mode == "--add-prefab" {
                    asset = Some(value()?)
                }
                if matches!(mode, "--template-as" | "--flatten-as") {
                    anyhow::ensure!(output.is_none(), "duplicate output");
                    output = Some(value()?);
                }
                action = Some(mode.to_owned());
            }
            Some("--check") => check = true,
            Some("--smoke") => smoke = true,
            Some("--save-as") if output.is_none() => output = Some(value()?),
            Some("--repair-parent") => repairs.push(Repair::Parent(
                SceneEntityId::from_u128(id()?),
                SceneEntityId::from_u128(id()?),
            )),
            Some("--repair-material") => repairs.push(Repair::Material(
                AssetGuid::from_u128(id()?),
                AssetGuid::from_u128(id()?),
            )),
            Some("--relink-library") => repairs.push(Repair::Library(value()?)),
            Some("--backend") => backend = Some(value()?),
            Some("--seconds") => seconds = value()?.parse()?,
            Some(s) if !s.starts_with('-') && path.is_none() => {
                path = Some(std::path::PathBuf::from(s))
            }
            _ => anyhow::bail!("unexpected argument {arg:?}"),
        }
    }
    anyhow::ensure!(
        seconds <= 180
            && !((check || output.is_some()) && (seconds > 0 || smoke))
            && (repairs.is_empty() || output.is_some())
            && !(check && output.is_some()),
        "invalid diagnostic options"
    );
    let path = path.unwrap_or_else(project::example);
    if let Some(mode) = action {
        anyhow::ensure!(
            !smoke
                && !check
                && seconds == 0
                && repairs.is_empty()
                && (matches!(
                    mode.as_str(),
                    "--apply" | "--instantiate" | "--template-as" | "--flatten-as" | "--add-prefab"
                ) == output.is_some()),
            "invalid action combination, see --help"
        );
        let mut project = project::Project::open(&path, backend.as_deref())?;
        match mode.as_str() {
            "--play-example" | "--play-case" => {
                return project::play::replay::headless(&project, request.as_deref());
            }
            "--prefabs" => {
                println!("{}", project.prefab_status());
                return Ok(());
            }
            "--template-as" | "--flatten-as" => {
                println!(
                    "SAVED {}",
                    project
                        .save_prefab_output(output.as_deref().unwrap(), mode == "--template-as")?
                        .display()
                );
                return Ok(());
            }
            "--add-prefab" => {
                let tx =
                    project.prefab_transaction(asset.as_deref().unwrap(), None, "instantiate")?;
                let receipt = project.transact(&tx, true)?;
                project.save_as(output.as_deref().unwrap())?;
                println!("{}", serde_json::to_string(&receipt)?);
                return Ok(());
            }
            _ => {}
        }
        if matches!(
            mode.as_str(),
            "--assets" | "--import" | "--relink" | "--instantiate"
        ) {
            if let Some(key) = asset {
                if mode == "--instantiate" {
                    let tx = project.model_transaction(&key, None)?;
                    project.transact(&tx, true)?;
                    println!(
                        "SAVED {}",
                        project.save_as(output.as_deref().unwrap())?.display()
                    );
                } else {
                    let job = project.begin_import(&key, relink.as_deref())?;
                    project.publish(job.run()?)?;
                }
            }
            println!("{}", project.assets.listing());
            return Ok(());
        }
        if mode == "--session" {
            return project::session::run(
                &mut project,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            );
        }
        return project::commands::headless(&mut project, request.as_deref(), output.as_deref());
    }
    if let Some(name) = output {
        let project = project::Project::stage(&path, backend.as_deref(), &repairs)?;
        let saved = project.save_as(&name)?;
        println!("PROJECT {}", project.summary());
        println!("SAVED {}", saved.display());
        return Ok(());
    }
    let project = project::Project::open(&path, backend.as_deref())?;
    println!("PROJECT {}", project.summary());
    if check {
        return Ok(());
    }
    shell::run(
        project,
        backend,
        if smoke && seconds == 0 { 8 } else { seconds },
        smoke,
    )
}

/// Keep non-Editor workspace builds independent of GPUI and prevent unsupported launches.
#[cfg(not(all(windows, target_arch = "x86_64")))]
fn main() {
    eprintln!("Rita Editor requires Windows x64");
    std::process::exit(1);
}
