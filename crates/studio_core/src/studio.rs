//! What the studio is: its name, its version, and each way to build with its engine.

use std::sync::Arc;

use crate::model::{Studio, WayStatus};
use crate::way::Way;

/// The studio and the engine each way finds on this machine. Each way is asked once.
pub fn describe(ways: &[Arc<dyn Way>]) -> Studio {
    Studio {
        name: crate::NAME.into(),
        version: crate::VERSION.into(),
        ways: ways.iter().map(|way| WayStatus { way: way.info(), engine: way.engine() }).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plain;

    #[test]
    fn the_studio_names_itself_and_each_way_with_its_engine() {
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(Plain::default())];
        let studio = describe(&ways);
        assert_eq!(
            (studio.name.as_str(), studio.version.as_str()),
            ("GameStudio16x", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(studio.ways[0].way.id, "plain");
        assert_eq!(studio.ways[0].engine.clone().value().unwrap().version, "1.2.3");
    }
}
