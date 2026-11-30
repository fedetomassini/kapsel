import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { validateDocumentationLinks, validateChangelog } from '../../scripts/Validate-Documentation.mjs';

function fixture(t, source, target = '# Target\n') {
  const root = mkdtempSync(join(tmpdir(), 'kapsel-docs-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'docs'));
  writeFileSync(join(root, 'README.md'), source);
  writeFileSync(join(root, 'docs', 'target.md'), target);
  return { root, document: join(root, 'README.md') };
}

test('resolves relative links and GitHub duplicate heading anchors', (t) => {
  const { root, document } = fixture(t, '[First](docs/target.md#api-contract) [Second](docs/target.md#api-contract-1)',
    '# API `Contract`\n\n## API Contract\n');
  assert.deepEqual(validateDocumentationLinks(root, [document]), []);
});

test('reports a removed document and a renamed heading independently', (t) => {
  const { root, document } = fixture(t, '[Missing](docs/missing.md) [Renamed](docs/target.md#old-heading)');
  const failures = validateDocumentationLinks(root, [document]);
  assert.equal(failures.length, 2);
  assert.match(failures[0], /docs\/missing.md/);
  assert.match(failures[1], /heading #old-heading does not exist/);
});

test('ignores remote links and fenced examples but checks real HTML assets', (t) => {
  const { root, document } = fixture(t, '[Web](https://example.com/no-network)\n```md\n[Example](missing.md)\n```\n<img src="missing.png">');
  const failures = validateDocumentationLinks(root, [document]);
  assert.equal(failures.length, 1);
  assert.match(failures[0], /missing.png/);
});

test('checks encoded file paths and same-document anchors', (t) => {
  const { root, document } = fixture(t, '# Local Section\n[Here](#local-section) [Space](docs/file%20name.md#target)');
  writeFileSync(join(root, 'docs', 'file name.md'), '# Target\n');
  assert.deepEqual(validateDocumentationLinks(root, [document]), []);
});

test('rejects links escaping the documentation root and directory targets', (t) => {
  const { root, document } = fixture(t, '[Outside](../outside.md) [Directory](docs)');
  const failures = validateDocumentationLinks(root, [document]);
  assert.equal(failures.length, 2);
  assert.match(failures[0], /escapes the documentation root/);
  assert.match(failures[1], /target is not a file/);
});

test('checks native version drift and skips private/generated documents', (t) => {
  const { root } = fixture(t, '# Fixture\n');
  rmSync(join(root, 'README.md'));
  mkdirSync(join(root, '.github'));
  for (const path of ['.github/README.md', '.github/CONTRIBUTING.md', '.github/CHANGELOG.md',
    '.github/CATALOG.md', '.github/SUPPORT.md',
    '.github/SECURITY.md', '.github/CODE_OF_CONDUCT.md', 'LICENSE', 'docs/README.md']) {
    writeFileSync(join(root, path), '# Fixture\n');
  }
  writeFileSync(join(root, '.github/CHANGELOG.md'), '# Changelog\n\n## 1.4.0 - 2026-11-30\n');
  mkdirSync(join(root, 'assets/fonts'), { recursive: true });
  writeFileSync(join(root, 'assets/fonts/LICENSE-Font-Awesome.txt'), 'Fixture');
  writeFileSync(join(root, 'package.json'), JSON.stringify({
    version: '1.4.0', license: 'MIT', engines: { node: '>=24' },
  }));
  writeFileSync(join(root, '.node-version'), '24');
  for (const directory of ['target', '.local']) {
    mkdirSync(join(root, directory));
    writeFileSync(join(root, directory, 'README.md'), '[Ignored](missing.md)');
  }
  const cargo = '[package]\nname = "fixture"\nversion = "1.4.0"\n\n[dependencies]\n';
  writeFileSync(join(root, 'Cargo.toml'), cargo);
  const script = fileURLToPath(new URL('../../scripts/Validate-Documentation.mjs', import.meta.url));
  const validate = () => spawnSync(process.execPath, [script, '--root', root], { encoding: 'utf8' });
  const valid = validate();
  assert.equal(valid.status, 0, valid.stderr);
  for (const name of ['README.md', 'CHANGELOG.md', 'CATALOG.md', 'CONTRIBUTING.md']) {
    writeFileSync(join(root, name), '# Duplicate\n');
    assert.ok(validate().stderr.includes(`Project document must live only in .github: ${name}`));
    rmSync(join(root, name));
  }
  rmSync(join(root, '.github/SECURITY.md'));
  assert.match(validate().stderr, /Required project document missing: .github\/SECURITY.md/);
  writeFileSync(join(root, '.github/SECURITY.md'), '# Fixture\n');
  writeFileSync(join(root, 'Cargo.toml'), cargo.replace('1.4.0', '1.4.1'));
  assert.match(validate().stderr, /Version mismatch/);
});

test('checks changelog version, real calendar dates, ordering and duplicate entries', () => {
  const current = '# Changelog\n\n## 1.4.0 - 2026-11-30\n';
  assert.deepEqual(validateChangelog(current + '\n### 1.3.0 - 2026-09-17\n', '1.4.0'), []);
  for (const [source, pattern] of [
    [current + '\n## Unreleased\n', /dated version entries/],
    [current.replace('1.4.0', '1.3.0'), /current version/],
    [current.replace('2026-11-30', '2026-02-30'), /invalid calendar date/],
    [current + '\n### 1.4.0 - 2026-10-31\n', /duplicate version/],
    [current + '\n### 1.3.0 - 2026-12-01\n', /newest first/],
  ]) {
    assert.match(validateChangelog(source, '1.4.0').join('\n'), pattern);
  }
});
