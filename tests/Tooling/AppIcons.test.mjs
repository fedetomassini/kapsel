import assert from 'node:assert/strict';
import test from 'node:test';
import { normalizeSvg } from '../../scripts/Sync-AppIcons.mjs';

test('preserves intrinsic geometry for browser artwork without a viewBox', () => {
  const svg = normalizeSvg(Buffer.from('<svg width="48" height="48"><path/></svg>'));
  assert.match(svg.toString(), /viewBox="0 0 48 48"/);
  assert.deepEqual(normalizeSvg(svg), svg);
});

test('gives small vector exports a high-resolution centered viewport without changing artwork', () => {
  const body = '<path fill="#123456" d="M0 0h24v24H0z"/>';
  const input = Buffer.from('<!DOCTYPE svg PUBLIC "legacy" "https://example.org/svg.dtd">'
    + '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">'
    + body + '</svg>');
  const output = normalizeSvg(input).toString();
  assert.match(output, /width="256" height="256" preserveAspectRatio="xMidYMid meet"/);
  assert.match(output, /viewBox="0 0 24 24"/);
  assert.ok(output.includes(body));
  assert.ok(!output.includes('DOCTYPE'));
  assert.equal(normalizeSvg(Buffer.from(output)).toString(), output);
});

test('refuses active, external, oversized or invalid artwork before embedding it', () => {
  for (const body of [
    '<script>alert(1)</script>', '<foreignObject/>', '<path onload="alert(1)"/>',
    '<image href="https://example.org/icon.png"/>', '<use href="../file.svg#icon"/>',
    '<path fill="url(https://example.org/icon.svg)"/>', '<!ENTITY x "bad">',
  ]) {
    assert.throws(() => normalizeSvg(Buffer.from(`<svg viewBox="0 0 24 24">${body}</svg>`)));
  }
  for (const viewBox of ['', '0 0 0 24', '0 0 -1 24', '0 0 NaN 24']) {
    assert.throws(() => normalizeSvg(Buffer.from(`<svg viewBox="${viewBox}"/>`)));
  }
  assert.throws(() => normalizeSvg(Buffer.alloc(256 * 1024 + 1)));
  assert.doesNotThrow(() => normalizeSvg(Buffer.from(
    '<svg viewBox="0 0 24 24"><use href="#local"/></svg>',
  )));
});
