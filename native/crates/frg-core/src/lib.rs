mod doc;
mod mesh;

pub use doc::{Bounds, Document, Joint, Material, Node, Skeleton};
pub use mesh::{Mesh, Morph, SkinSet};

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ENGINE_NAME: &str = "formrig";

pub type Mat = [f32; 16];

pub const IDENTITY: Mat = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
