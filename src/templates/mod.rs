use askama::Template;

/// Template for the home page.
///
/// Renders the home.html template which displays a "Hello World" message.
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
    fn test_home_template_contains_hello_world() {
        let template = HomeTemplate;
        let rendered = template.render().expect("Failed to render template");
        assert!(rendered.contains("Hello World"));
    }
}
