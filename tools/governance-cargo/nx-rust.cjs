const { posix } = require('node:path');
const rust = require('@anarchitects/nx-rust');
const [pattern, infer] = rust.createNodes;
const macArm = process.platform === 'darwin' && process.arch === 'arm64';

// The reviewed cache is host-specific. Keep the same inferred producers
// on other hosts, in CI and for ordinary builds, with fresh staging.
exports.name = rust.name;
exports.createDependencies = rust.createDependencies;
exports.createNodes = [
  pattern,
  (files, options, context) => {
    const local =
      macArm &&
      process.env.NX_NO_CLOUD === 'true' &&
      process.env.NX_DISABLE_REMOTE_CACHE === 'true' &&
      process.env.NX_DAEMON === 'false';
    const selected = structuredClone(options);
    if (!local) {
      for (const member of Object.values(selected.members)) {
        if (member.stageBuilds?.release)
          delete member.stageBuilds.release.localCache;
        if (member.nodeApi?.native) delete member.nodeApi.native.localCache;
      }
    }
    // Preserve the plugin's check for overlapping manifest owners.
    const nx = context.nxJsonConfiguration;
    const plugins = nx.plugins.map((entry) =>
      entry.plugin === './tools/governance-cargo/nx-rust.cjs'
        ? { ...entry, plugin: rust.name }
        : entry,
    );
    const nodes = infer(files, selected, {
      ...context,
      nxJsonConfiguration: { ...nx, plugins },
    });
    // Only the fresh addon needs the Cargo home remap. Reviewed builds
    // isolate and remap their own registry, and reject caller flags.
    if (!local && macArm) {
      for (const [file, { projects }] of nodes) {
        const binding = selected.members[file]?.nodeApi;
        if (!binding?.native) continue;
        const target =
          projects[posix.dirname(file)].targets[binding.tasks.build];
        target.configurations = { fresh: {} };
        target.defaultConfiguration = 'fresh';
      }
    }
    return nodes;
  },
];
