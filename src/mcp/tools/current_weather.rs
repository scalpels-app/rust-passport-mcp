use mcp::{Annotations, Request, Response, Tool};
use schemars::JsonSchema;
use serde::Deserialize;

pub struct CurrentWeather;

#[derive(Deserialize, JsonSchema)]
pub struct Input {
    /// The city to get the weather for.
    location: String,
    /// The temperature units to use.
    #[serde(default)]
    units: Units,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    #[default]
    Celsius,
    Fahrenheit,
}

impl Tool for CurrentWeather {
    type Input = Input;

    const NAME: &'static str = "current-weather";
    const DESCRIPTION: &'static str = "Fetches the current weather for a city.";

    fn annotations(&self) -> Option<Annotations> {
        Some(Annotations::new().read_only(true))
    }

    async fn handle(&self, input: Input, _request: Request) -> laravel::Result<Response> {
        let temperature = match input.units {
            Units::Celsius => "21°C",
            Units::Fahrenheit => "70°F",
        };

        Ok(Response::text(format!("It's {temperature} and sunny in {}.", input.location)))
    }
}
