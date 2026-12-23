import assert from 'node:assert/strict';
import { join, relative } from 'node:path';
import ts from 'typescript';
import {
  cases,
  surface,
  verifyCase,
  verifyRuntimeSurface,
} from '../../packages/governance/core/tests/conformance/replay.ts';

export async function verifyCoreSurface(root, manifest, core) {
  verifyRuntimeSurface(core);

  const declarations = join(root, manifest.exports['.'].types);
  const program = ts.createProgram([declarations], {
    module: ts.ModuleKind.NodeNext,
    types: [],
  });
  const checker = program.getTypeChecker();
  const entry = program.getSourceFile(declarations);
  const symbols = checker.getExportsOfModule(
    checker.getSymbolAtLocation(entry),
  );
  const inventory = {};
  for (const symbol of symbols) {
    const target =
      symbol.flags & ts.SymbolFlags.Alias
        ? checker.getAliasedSymbol(symbol)
        : symbol;
    const source = target.declarations[0].getSourceFile().fileName;
    const group = relative(join(root, 'dist'), source).split('\\').join('/');
    const names = (inventory[group] ??= { values: [], types: [] });
    names[Object.hasOwn(core, symbol.name) ? 'values' : 'types'].push(
      symbol.name,
    );
  }
  for (const group of Object.values(inventory)) {
    group.values.sort();
    group.types.sort();
  }
  assert.deepStrictEqual(inventory, surface);
  for (const entry of cases) await verifyCase(core, entry);
  return { exports: symbols.length, cases: cases.length };
}
