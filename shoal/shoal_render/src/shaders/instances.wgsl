// What each drawn instance carries (`InstanceU`, batch.rs): its model matrix and its
// normal's, whose spare row carries the item's own numbers.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
