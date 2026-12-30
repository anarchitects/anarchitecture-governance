const { posix } = require('node:path');
const rust = require('@anarchitects/nx-rust');
const [pattern, infer] = rust.createNodes;

// The two reviewedRegistry digests cover the Apple ARM64 Cargo closure.
// nx-rust checks them even when the host cannot restore compiled artifacts.
const reviewedHost = process.platform === 'darwin' && process.arch === 'arm64';
exports.name = rust.name;
exports.createDependencies = rust.createDependencies;
exports.createNodes = [
  pattern,
  (files, options, context) => {
    const local =
      process.env.NX_NO_CLOUD === 'true' &&
      process.env.NX_DISABLE_REMOTE_CACHE === 'true' &&
      process.env.NX_DAEMON === 'false';
    const selected = structuredClone(options);
    for (const member of Object.values(selected.members)) {
      for (const build of [
        member.stageBuilds?.release,
        member.nodeApi?.native,
      ]) {
        if (!build?.localCache) continue;
        // Leave artifact cache eligibility to nx-rust. Never supply a review
        // for a different dependency graph or bypass a failed review.
        if (!local || (build.localCache.reviewedRegistry && !reviewedHost))
          delete build.localCache;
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
    if (!local && reviewedHost) {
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
