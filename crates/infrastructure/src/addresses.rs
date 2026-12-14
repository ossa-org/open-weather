/// Where each provider answers.
#[derive(Debug, Clone)]
pub struct Addresses {
    pub open_meteo: String,
    pub open_meteo_air: String,
    pub open_meteo_places: String,
    pub met_norway: String,
    pub imgw: String,
    pub gios: String,
    pub inpost: String,
    pub sensor_community: String,
    pub nws: String,
    pub canada: String,
    pub bright_sky: String,
}

impl Default for Addresses {
    fn default() -> Self {
        Self {
            open_meteo: "https://api.open-meteo.com".to_owned(),
            open_meteo_air: "https://air-quality-api.open-meteo.com".to_owned(),
            open_meteo_places: "https://geocoding-api.open-meteo.com".to_owned(),
            met_norway: "https://api.met.no".to_owned(),
            imgw: "https://danepubliczne.imgw.pl".to_owned(),
            gios: "https://api.gios.gov.pl".to_owned(),
            inpost: "https://api-pl-points.easypack24.net".to_owned(),
            sensor_community: "https://data.sensor.community".to_owned(),
            nws: "https://api.weather.gov".to_owned(),
            canada: "https://api.weather.gc.ca".to_owned(),
            bright_sky: "https://api.brightsky.dev".to_owned(),
        }
    }
}

impl Addresses {
    /// All of them played by one server, such as the one in `crates/pretend`.
    pub fn all_at(server: &str) -> Self {
        let at = |name: &str| format!("{server}/{name}");
        Self {
            open_meteo: at("open-meteo"),
            open_meteo_air: at("open-meteo-air"),
            open_meteo_places: at("open-meteo-places"),
            met_norway: at("met-norway"),
            imgw: at("imgw"),
            gios: at("gios"),
            inpost: at("inpost"),
            sensor_community: at("sensor-community"),
            nws: at("nws"),
            canada: at("canada"),
            bright_sky: at("bright-sky"),
        }
    }
}
