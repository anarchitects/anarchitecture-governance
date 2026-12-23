// Adapted from Modeling's Nx VersionActions pattern for one explicit, leaf crate.
// Cargo owns the lock. The private path-dependent bridge has no version range.
const assert = require('node:assert/strict');
const { VersionActions } = require('nx/release');

const manifest = 'packages/governance/core/rust/Cargo.toml';
const field = /^version = "(\d+\.\d+\.\d+)"$/gm;

module.exports = class CoreVersions extends VersionActions {
  validManifestFilenames = ['Cargo.toml'];
  excludeManifestsFromFormatting = true;

  async readCurrentVersionFromSourceManifest(tree) {
    assert.equal(this.projectGraphNode.name, 'governance-core-rust');
    assert.equal(this.manifestsToUpdate[0].manifestPath, manifest);
    const text = tree.read(manifest, 'utf8');
    assert.ok(text.startsWith('[package]\nname = "anarchitects-governance-core"\nversion = '));
    const matches = [...text.matchAll(field)];
    assert.equal(matches.length, 1);
    return { currentVersion: matches[0][1], manifestPath: manifest };
  }

  async readCurrentVersionFromRegistry() {
    throw new Error('Require verified release history');
  }

  async readDependencies() {
    return [];
  }

  async updateProjectVersion(tree, version) {
    await this.readCurrentVersionFromSourceManifest(tree);
    tree.write(manifest, tree.read(manifest, 'utf8').replace(field, `version = "${version}"`));
    return [`Update ${manifest} to ${version}`];
  }

  async updateProjectDependencies(tree, graph, updates) {
    assert.deepEqual(Object.keys(updates), []);
    return [];
  }
};
