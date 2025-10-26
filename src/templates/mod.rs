use askama::Template;

/// Template for the home page.
///
/// Renders the home.html template which displays the Blossom file server interface.
#[derive(Template)]
#[template(path = "home.html")]
pub struct HomeTemplate;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_home_template_renders() {
        let template = HomeTemplate;
        let result = template.render();
        assert!(result.is_ok());
    }

    #[test]
    fn test_home_template_contains_blossom() {
        let template = HomeTemplate;
        let rendered = template.render().expect("Failed to render template");
        assert!(rendered.contains("Blossom"));
    }
}
