use super::manifest::ExtensionManifest;
use super::param_spec::ExtensionParamSpec;

pub trait WhiteboxDspExtension {
    fn manifest(&self) -> &ExtensionManifest;
    fn param_specs(&self) -> &[ExtensionParamSpec];
    fn reset(&mut self, sample_rate_hz: f32);
    fn set_param_normalized(&mut self, param_id: u32, normalized: f32);
    fn process_block(&mut self, input: &[f32], output: &mut [f32]);
}
