// The GPU's pipelines compiled side by side. Asked for plainly, as wgpu does, a browser compiles
// them one after another and everything else waits: over a minute for the game's. So each is asked
// for the other way, and stands in for itself until it is made or a pass wants it.

const compiling = new Set();

class Pipeline {
  constructor(plainly, beside) {
    this.plainly = plainly;
    const compile = beside.then(
      (made) => (this.made ??= made),
      // Asked again plainly, a wrong one is told as any other of the GPU's errors.
      () => this.now(),
    );
    compiling.add(compile);
    compile.finally(() => compiling.delete(compile));
  }

  now() {
    return (this.made ??= this.plainly());
  }

  getBindGroupLayout(group) {
    return this.now().getBindGroupLayout(group);
  }
}

export function compileBeside() {
  for (const kind of ["createRenderPipeline", "createComputePipeline"]) {
    const plainly = GPUDevice.prototype[kind];
    const beside = GPUDevice.prototype[`${kind}Async`];
    GPUDevice.prototype[kind] = function (how) {
      return new Pipeline(() => plainly.call(this, how), beside.call(this, how));
    };
  }
  for (const pass of [GPURenderPassEncoder, GPURenderBundleEncoder, GPUComputePassEncoder]) {
    const set = pass.prototype.setPipeline;
    pass.prototype.setPipeline = function (pipeline) {
      set.call(this, pipeline.now());
    };
  }
}

// Nothing to wait for but after a start, or a change of the settings that makes others.
export const compiled = () => (compiling.size ? Promise.all(compiling) : null);
