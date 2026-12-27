//! `bae plugin`: with what the host has (`check`, `list`), installing, removing and packing.
//!
//! With `--json` every answer is one object with a `status`. It ends with 0 when it did what it
//! was asked, 2 when the package is at fault, 3 when somebody has to approve, 1 otherwise.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bae_app::{AppBuilder, AppModule, Registry};
use bae_i18n::tr;
use bae_platform::AppDirs;
use bae_platform::cli::{CliSubcommand, SubcommandContext};
use bae_plugin::PluginManifest;
use bae_plugin::locale::Locale;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use serde_json::{Value, json};

use crate::{Ask, Done, Installed, Level, Origin, Problem, Staged, Store};

/// Somebody has to approve first.
const APPROVE: u8 = 3;
const PACKAGE: u8 = 2;

/// Puts `install`, `remove` and the others beside what `bae plugin` has already. After
/// `bae_plugin::PluginModule`.
#[derive(Debug, Default)]
pub struct MarketModule;

impl AppModule for MarketModule {
    fn name(&self) -> &str {
        "bae-market"
    }

    fn build(&self, app: &mut AppBuilder) {
        crate::register_words();
        let plugin = CliSubcommand::new("plugin", "Install, remove, check and list plugins")
            .with_args(|cmd| arguments(bae_plugin::module::args(cmd)))
            .uses_plugins_for(bae_plugin::module::needs_plugins)
            .with_run(run);
        let registry: std::sync::Arc<Registry<CliSubcommand>> = app.registry();
        let owner = app.current_owner();
        if let Err(error) = registry.replace(owner, "plugin", std::sync::Arc::new(plugin)) {
            tracing::warn!("plugin subcommand not registered: {error}");
        }
    }
}

fn arguments(cmd: Command) -> Command {
    let json = || {
        Arg::new("json")
            .long("json")
            .action(ArgAction::SetTrue)
            .help("Print machine-readable JSON")
    };
    let package = |help: &'static str| {
        Arg::new("package")
            .value_name("PACKAGE")
            .required(true)
            .value_parser(value_parser!(PathBuf))
            .help(help)
    };
    let id = || {
        Arg::new("id")
            .value_name("ID")
            .required(true)
            .num_args(1..)
            .help("Plugin ids, as `bae plugin list` has them")
    };
    cmd.subcommand(
        Command::new("install")
            .about("Install a plugin from a .baeplugin file or a folder")
            .arg(package(
                "A .baeplugin file, or a folder with bae-plugin.toml",
            ))
            .arg(
                Arg::new("approve")
                    .long("approve")
                    .value_name("APPROVAL")
                    .help("Approve what the plugin asks for: the code the first try printed"),
            )
            .arg(json()),
    )
    .subcommand(
        Command::new("remove")
            .visible_alias("uninstall")
            .about("Remove installed plugins (projects keep what they have of them)")
            .arg(id())
            .arg(json()),
    )
    .subcommand(
        Command::new("enable")
            .about("Load plugins again that were disabled")
            .arg(id())
            .arg(json()),
    )
    .subcommand(
        Command::new("disable")
            .about("Keep plugins installed without loading them")
            .arg(id())
            .arg(json()),
    )
    .subcommand(
        Command::new("info")
            .about("Show what a package contains and what it asks for")
            .arg(package(
                "A .baeplugin file, a folder, or the id of an installed plugin",
            ))
            .arg(json()),
    )
    .subcommand(
        Command::new("pack")
            .about("Check a plugin folder and write it as one .baeplugin file")
            .arg(package("The folder with bae-plugin.toml"))
            .arg(
                Arg::new("out")
                    .long("out")
                    .short('o')
                    .value_name("PATH")
                    .value_parser(value_parser!(PathBuf))
                    .help("The file, or the folder it goes into (default: this one)"),
            )
            .arg(json()),
    )
}

/// What a command has to say: to people, and to programs.
struct Answer {
    text: String,
    json: Value,
    code: ExitCode,
}

impl Answer {
    fn new(text: impl Into<String>, json: Value) -> Self {
        Self {
            text: text.into(),
            json,
            code: ExitCode::SUCCESS,
        }
    }
}

fn run(ctx: &mut SubcommandContext<'_>) -> anyhow::Result<ExitCode> {
    let Some((name, matches)) = ctx.matches.subcommand() else {
        return Ok(ExitCode::from(PACKAGE));
    };
    if ["check", "list", "runner"].contains(&name) {
        return bae_plugin::module::run(ctx);
    }
    let dirs = ctx.app.resource::<AppDirs>();
    let dirs = dirs.ok_or_else(|| anyhow::anyhow!("no folders to install into"))?;
    let store = Store::new(dirs);
    let done = match name {
        "install" => install(&store, matches),
        "remove" => each(matches, |id| remove(&store, id)),
        "enable" => each(matches, |id| enable(&store, dirs, id, true)),
        "disable" => each(matches, |id| enable(&store, dirs, id, false)),
        "info" => info(&store, matches),
        "pack" => pack(&store, matches),
        other => anyhow::bail!("unknown subcommand {other}"),
    };
    let answer = done.unwrap_or_else(|problem| failed(&problem));
    if matches.get_flag("json") {
        println!("{}", serde_json::to_string_pretty(&answer.json)?);
    } else if answer.code == ExitCode::SUCCESS {
        println!("{}", answer.text);
    } else {
        eprintln!("{}", answer.text);
    }
    Ok(answer.code)
}

fn failed(problem: &Problem) -> Answer {
    let mut json = json!({
        "status": "error",
        "code": problem.code(),
        "message": problem.sentence(),
    });
    let mut text = problem.sentence();
    if let Problem::Invalid(all) = problem {
        let all: Vec<String> = all.iter().map(ToString::to_string).collect();
        for more in &all[1.min(all.len())..] {
            text += &format!("\n  {more}");
        }
        json["problems"] = json!(all);
    }
    Answer {
        text,
        json,
        code: ExitCode::from(if problem.of_the_package() { PACKAGE } else { 1 }),
    }
}

fn path(matches: &ArgMatches) -> &Path {
    matches.get_one::<PathBuf>("package").expect("required")
}

fn install(store: &Store, matches: &ArgMatches) -> Result<Answer, Problem> {
    let from = path(matches);
    let staged = store.stage(from)?;
    let (id, version) = (staged.id().to_owned(), staged.package.version().to_string());
    let name = name(staged.manifest(), &staged.package.locale);
    let about = summary(staged.manifest(), &staged.package.locale);
    let approval = matches.get_one::<String>("approve");
    let done = match store.install(staged, Origin::File, approval.map(String::as_str)) {
        Err(Problem::Approval(ask)) => {
            let again = format!(
                "bae plugin install {} --approve {}",
                quoted(from),
                ask.approval
            );
            return Ok(approve(&about, &ask, &again));
        }
        done => done?,
    };
    let say = |text: &str| {
        tr(text)
            .replace("{name}", &name)
            .replace("{version}", &version)
    };
    let (status, text, before) = match &done {
        Done::Installed => ("installed", say("{name} {version} is installed."), None),
        Done::AlreadyThere => (
            "unchanged",
            say("{name} {version} was installed already."),
            None,
        ),
        Done::Instead(before) => (
            "updated",
            say("{name} is {version} now, it was {before}.")
                .replace("{before}", &before.to_string()),
            Some(before.to_string()),
        ),
    };
    Ok(Answer::new(
        format!("{text}\n{}", tr(LATER)),
        json!({"status": status, "id": id, "version": version, "before": before}),
    ))
}

const LATER: &str = "BAE loads it when it starts. One that is open finds it with Preferences > Plug-in & Script Folders > Search Again.";

fn quoted(path: &Path) -> String {
    let path = path.display().to_string();
    match path.contains(' ') {
        true => format!("\"{path}\""),
        false => path,
    }
}

/// What it asks for, and how to say yes.
fn approve(about: &str, ask: &Ask, again: &str) -> Answer {
    let mut text = format!("{about}\n{}\n", tr(asks(ask.level)));
    for grant in &ask.grants {
        let mark = if grant.serious { '!' } else { '-' };
        text += &format!("  {mark} {}\n", grant.sentence());
    }
    text += &format!("{}\n  {again}", tr("To install it, approve that:"));
    Answer {
        text,
        json: json!({
            "status": "approval_required",
            "level": ask.level,
            "asks": grants(ask),
            "approval": ask.approval,
        }),
        code: ExitCode::from(APPROVE),
    }
}

/// How what it asks for begins.
fn asks(level: Level) -> &'static str {
    match level {
        Level::Native => {
            "It is a program of its own and can do everything you can. It says that it will:"
        }
        _ => "It carries a script, which could:",
    }
}

fn grants(ask: &Ask) -> Value {
    let one = |g: &crate::Grant| json!({"key": g.key, "text": g.sentence(), "serious": g.serious});
    ask.grants.iter().map(one).collect()
}

/// Does `what` with every id. The first problem is the answer; what was done before stays so.
fn each(
    matches: &ArgMatches,
    what: impl Fn(&str) -> Result<(String, Value), Problem>,
) -> Result<Answer, Problem> {
    let ids = matches.get_many::<String>("id").into_iter().flatten();
    let (mut text, mut json) = (Vec::new(), Vec::new());
    for id in ids {
        let (line, value) = what(id)?;
        text.push(line);
        json.push(value);
    }
    Ok(Answer::new(
        text.join("\n"),
        json!({"status": "done", "plugins": json}),
    ))
}

fn remove(store: &Store, id: &str) -> Result<(String, Value), Problem> {
    let gone = store.remove(id)?;
    let text = tr("{name} is removed. Projects that use it keep what they have of it.");
    Ok((
        text.replace("{name}", &name(&gone.manifest, &gone.locale)),
        json!({"id": id, "version": gone.record.version.to_string()}),
    ))
}

fn enable(store: &Store, dirs: &AppDirs, id: &str, on: bool) -> Result<(String, Value), Problem> {
    let there = bae_plugin::PluginHost::scan(&bae_plugin::plugin_dirs(dirs)).candidates;
    if !there.iter().any(|c| c.manifest.plugin.id == id) {
        return Err(Problem::NotInstalled(id.to_owned()));
    }
    let changed = store.enable(id, on)?;
    let text = match on {
        true => "{id} is loaded again from the next start on.",
        false => "{id} stays installed and is not loaded from the next start on.",
    };
    Ok((
        tr(text).replace("{id}", id),
        json!({"id": id, "enabled": on, "changed": changed}),
    ))
}

fn pack(store: &Store, matches: &ArgMatches) -> Result<Answer, Problem> {
    let staged = store.stage(path(matches))?;
    let out = matches.get_one::<PathBuf>("out").cloned();
    let packed = crate::pack(&staged, &out.unwrap_or_else(|| PathBuf::from(".")))?;
    Ok(Answer::new(
        format!(
            "{}\n  size   {}\n  sha256 {}",
            packed.file.display(),
            packed.size,
            packed.sha256
        ),
        json!({
            "status": "packed",
            "id": staged.id(),
            "version": staged.package.version().to_string(),
            "file": packed.file,
            "size": packed.size,
            "sha256": packed.sha256,
        }),
    ))
}

/// The name in the user's language.
fn name(manifest: &PluginManifest, locale: &Locale) -> String {
    let zh = (bae_i18n::lang() == bae_i18n::Lang::Zh).then(|| locale.get(&["plugin", "name"]));
    zh.flatten().unwrap_or(&manifest.plugin.name).to_owned()
}

/// `Vignette 1.0.0, com.example.vignette`, what it is and by whom.
fn summary(manifest: &PluginManifest, locale: &Locale) -> String {
    let p = &manifest.plugin;
    let mut text = format!("{} {} ({})", name(manifest, locale), p.version, p.id);
    let zh =
        (bae_i18n::lang() == bae_i18n::Lang::Zh).then(|| locale.get(&["plugin", "description"]));
    let description = zh.flatten().unwrap_or(&p.description);
    if !description.is_empty() {
        text += &format!("\n{description}");
    }
    if !p.authors.is_empty() {
        text += &format!("\n{} {}", tr("By"), p.authors.join(", "));
    }
    text
}

fn contents(manifest: &PluginManifest) -> Value {
    let files = |list: &[bae_plugin::manifest::FileDecl]| -> Value {
        list.iter().map(|f| f.name.as_str()).collect()
    };
    json!({
        "effects": manifest.effects.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        "presets": files(&manifest.presets),
        "templates": files(&manifest.templates),
        "commands": manifest.commands.iter().map(|c| c.name.as_str())
            .chain(manifest.automations.iter().map(|a| a.name.as_str())).collect::<Vec<_>>(),
    })
}

fn info(store: &Store, matches: &ArgMatches) -> Result<Answer, Problem> {
    let from = path(matches);
    let id = from.to_str().filter(|_| !from.exists());
    match id {
        Some(id) => Ok(info_installed(&store.get(id)?)),
        None => Ok(info_package(&store.stage(from)?)),
    }
}

fn describe(manifest: &PluginManifest, locale: &Locale) -> (String, Value) {
    let p = &manifest.plugin;
    let mut text = summary(manifest, locale);
    let inside = contents(manifest);
    for (what, names) in inside.as_object().into_iter().flatten() {
        let names: Vec<&str> = (names.as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect();
        if !names.is_empty() {
            text += &format!("\n  {what}: {}", names.join(", "));
        }
    }
    let json = json!({
        "id": p.id,
        "version": p.version.to_string(),
        "name": p.name,
        "name_zh": locale.get(&["plugin", "name"]),
        "description": p.description,
        "description_zh": locale.get(&["plugin", "description"]),
        "authors": p.authors,
        "license": p.license,
        "homepage": p.homepage,
        "level": Level::of(manifest),
        "contents": inside,
    });
    (text, json)
}

fn info_installed(installed: &Installed) -> Answer {
    let (mut text, mut json) = describe(&installed.manifest, &installed.locale);
    let changed = installed.changed();
    if !installed.enabled {
        text += &format!("\n{}", tr("It is disabled."));
    }
    if changed {
        text += &format!("\n{}", tr("Its files were changed after it was installed."));
    }
    json["installed"] = json!({
        "path": installed.path,
        "enabled": installed.enabled,
        "changed": changed,
        "fingerprint": installed.record.fingerprint,
        "origin": installed.record.origin,
    });
    json["status"] = json!("installed");
    Answer::new(text, json)
}

fn info_package(staged: &Staged) -> Answer {
    let (mut text, mut json) = describe(staged.manifest(), &staged.package.locale);
    match staged.ask() {
        Some(ask) => {
            text += &format!("\n{}", tr(asks(ask.level)));
            for grant in &ask.grants {
                text += &format!("\n  - {}", grant.sentence());
            }
            json["asks"] = grants(&ask);
            json["approval"] = json!(ask.approval);
        }
        None => text += &format!("\n{}", tr("It carries no code.")),
    }
    if let Err(problem) = staged.fits() {
        text += &format!("\n{}", problem.sentence());
        json["not_here"] = json!({"code": problem.code(), "message": problem.sentence()});
    }
    json["fingerprint"] = json!(staged.fingerprint);
    json["size"] = json!(staged.size);
    json["status"] = json!("package");
    Answer::new(text, json)
}
