//! A compute shader's steps, told what to cover: a group's size is read from its shader (ADR 0581).

pub(crate) struct ComputeShader {
    module: wgpu::ShaderModule,
    source: String,
}

impl ComputeShader {
    pub fn new(device: &wgpu::Device, label: &str, name: &str) -> ComputeShader {
        ComputeShader {
            module: crate::shader(device, label, name),
            source: crate::wgsl::source(name),
        }
    }

    pub fn step(
        &self,
        device: &wgpu::Device,
        label: &str,
        layout: &wgpu::PipelineLayout,
        entry: &str,
    ) -> Step {
        Step {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                module: &self.module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            }),
            group: group_of(&self.source, entry),
        }
    }
}

pub(crate) enum Covers {
    /// So many threads each way, the last group part idle.
    Texels([u32; 3]),
    /// For a step whose threads are not texels: a row's, or the directions seen from one.
    Groups([u32; 3]),
}

pub(crate) struct Step {
    pipeline: wgpu::ComputePipeline,
    group: [u32; 3],
}

impl Step {
    pub fn layout(&self, group: u32) -> wgpu::BindGroupLayout {
        self.pipeline.get_bind_group_layout(group)
    }

    pub fn run(&self, pass: &mut wgpu::ComputePass<'_>, covers: Covers) {
        let [x, y, z] = match covers {
            Covers::Texels(size) => std::array::from_fn(|i| size[i].div_ceil(self.group[i])),
            Covers::Groups(groups) => groups,
        };
        pass.set_pipeline(&self.pipeline);
        pass.dispatch_workgroups(x, y, z);
    }
}

/// The `@workgroup_size` an entry is written under; 1 where it says none.
fn group_of(source: &str, entry: &str) -> [u32; 3] {
    let told = "@workgroup_size(";
    let (before, _) = source
        .split_once(&format!("fn {entry}("))
        .unwrap_or_else(|| panic!("no step {entry}"));
    let from = before.rfind(told).expect("a compute step's group") + told.len();
    let (sizes, _) = before[from..].split_once(')').expect("a group's end");
    let mut group = [1; 3];
    for (size, told) in group.iter_mut().zip(sizes.split(',')) {
        *size = told.trim().parse().expect("a group's size in figures");
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_steps_group_is_read_as_its_shader_is() {
        let mut steps = 0;
        for name in crate::wgsl::names() {
            let source = crate::wgsl::source(name);
            let Ok(module) = naga::front::wgsl::parse_str(&source) else {
                continue;
            };
            let compute = module.entry_points.iter();
            for entry in compute.filter(|e| e.stage == naga::ShaderStage::Compute) {
                let read = group_of(&source, &entry.name);
                assert_eq!(read, entry.workgroup_size, "{name}: {}", entry.name);
                steps += 1;
            }
        }
        assert!(steps > 20, "{steps} steps");
    }
}
