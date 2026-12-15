use minijinja::{context, Environment};
use std::sync::Arc;

#[derive(Clone)]
pub struct TemplateEngine {
    env: Arc<Environment<'static>>,
}

impl TemplateEngine {
    pub fn new() -> Result<Self, minijinja::Error> {
        let mut env = Environment::new();
        env.add_template("base.html", include_str!("../../templates/base.html"))?;
        env.add_template("login.html", include_str!("../../templates/login.html"))?;
        env.add_template(
            "dashboard_placeholder.html",
            include_str!("../../templates/dashboard_placeholder.html"),
        )?;
        Ok(Self { env: Arc::new(env) })
    }

    pub fn render_login(&self) -> Result<String, minijinja::Error> {
        self.env.get_template("login.html")?.render(context!())
    }

    pub fn render_panel(
        &self,
        area: &str,
        username: &str,
        rol: &str,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("dashboard_placeholder.html")?
            .render(context!(area => area, username => username, rol => rol))
    }
}
