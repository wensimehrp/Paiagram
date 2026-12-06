use paiagram_core::{RouteCache, RouteKey, Wfc, World};
use paiagram_oudia::ast::SerializeToOud;
use paiagram_oudia::display_settings::DisplaySettings;
use paiagram_oudia::ir::*;

pub struct ExportOuDia {
    pub world: World,
    pub route: RouteKey,
    pub is_oudia_second: bool,
}

impl paiagram_rw::ExportObject for ExportOuDia {
    fn extension(&self) -> &str {
        "oud"
    }
    fn default_filename(&self) -> &str {
        "exported"
    }
    fn write_to_vec(&mut self, mut buf: Vec<u8>) -> std::io::Result<Vec<u8>> {
        let route = self
            .world
            .routes
            .get(&self.route)
            .ok_or(std::io::Error::other("Route does not exist in world"))?;
        let root = make_root(&self.world, route);
        if self.is_oudia_second {
            root.serialize_oud_to(&mut buf).map(|_| buf)
        } else {
            root.to_shift_jis_string()
        }
    }
}

fn make_root(world: &World, route: &Wfc<paiagram_core::Route, RouteCache>) -> Root {
    Root {
        file_type: "OuDiaSecond.1.16".into(),
        route: Route {
            name: route.name.clone(),
            outbound_short_name: None,
            inbound_short_name: None,
            start_time: None,
            stations: Vec::new(),
            service_classes: Vec::new(),
            diagrams: Vec::new(),
            comment: None,
        },
        display_settings: DisplaySettings::default(),
        windows: None,
        comment: Some(concat!("Exported by Paiagram", env!("CARGO_PKG_VERSION")).into()),
    }
}
