// `InstanceU` (batch.rs): the normal matrix's spare row carries the item's own numbers.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
