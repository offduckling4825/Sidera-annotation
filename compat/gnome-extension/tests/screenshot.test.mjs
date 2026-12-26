import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';

const source = readFileSync(new URL('../screenshot.js', import.meta.url), 'utf8');
const {screenshotTarget} = await import(`data:text/javascript,${encodeURIComponent(source)}`);
const stamp = '2026-12-26_10-18-05';

test('screen, whiteboard and presentation labels come from the original click', () => {
    for (const [folder, label] of [
        ['白板下截图', '白板第3页'],
        ['PPT放映时截图', '一次函数（复习） α + β_第12页'],
        ['PPT放映时截图', 'PPT放映'],
        ['其他截图', '屏幕截图'],
    ]) {
        const target = {folder, stem: `${stamp}_${label}`};
        assert.deepEqual(screenshotTarget(target), target);
    }
    assert.deepEqual(screenshotTarget({}, () => stamp), {folder: '其他截图', stem: `${stamp}_屏幕截图`});
});

test('the bridge cannot supply a path or invalid screenshot name', () => {
    const folder = 'PPT放映时截图';
    for (const stem of ['plain', null, `${stamp}_`, `${stamp}_../out`, `${stamp}_a\\b`,
        `${stamp}_a\0b`, `${stamp}_a\nb`, `${stamp}_a\u202eb`, `${stamp}_${'题'.repeat(100)}`])
        assert.throws(() => screenshotTarget({folder, stem}));
    for (const bad of ['../其他截图', '/tmp', 'constructor', null])
        assert.throws(() => screenshotTarget({folder: bad, stem: `${stamp}_屏幕截图`}));
});
