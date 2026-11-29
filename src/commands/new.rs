//! Bootstrap a template manifest without resolving a source or opening Git.

use tpl::ops::{self, OpError};

use crate::cli::GlobalArgs;
use crate::theme::Theme;

pub fn run(global: &GlobalArgs) -> Result<u8, OpError> {
    let outcome = ops::new_template(&super::current_dir()?)?;
    // Bootstrapping needs neither a source cache nor personal configuration;
    // an unrelated invalid user config must not prevent creating a manifest.
    let out = super::Reporter {
        theme: Theme::resolve(global.color),
        global: global.clone(),
    };
    out.say("Created template.toml");
    if global.json {
        println!(
            "{}",
            crate::report::success(serde_json::json!({
                "path": tpl::template::MANIFEST_NAME,
                "name": outcome.name,
            }))
        );
    }
    Ok(crate::exit::SUCCESS)
}
