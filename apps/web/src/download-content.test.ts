import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { downloadContent, exportErrorMessage } from './download-content';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: vi.fn() }));
const host = vi.mocked(invoke);
const chunk = 1024 * 1024;

describe('native report and JSON file dialog transport', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(isTauri).mockReturnValue(true);
  });

  it('sends bounded raw chunks and validates the exact UTF-8 byte count', async () => {
    const raw = 'á'.repeat(chunk / 2) + '⚽';
    host.mockResolvedValueOnce('1').mockResolvedValueOnce(chunk).mockResolvedValueOnce(chunk + 3).mockResolvedValueOnce(chunk + 3);
    expect(await downloadContent(raw, 'application/json', 'report.json')).toBe('saved');
    expect(host.mock.calls[0]).toEqual(['begin_native_export', { filename: 'report.json', size: chunk + 3 }]);
    const first = host.mock.calls[1]!;
    const second = host.mock.calls[2]!;
    expect(first[0]).toBe('append_native_export');
    expect(first[2]).toEqual({ headers: {'x-managerhub-export-id': '1'} });
    expect((first[1] as ArrayBuffer).byteLength).toBe(chunk);
    expect(new TextDecoder().decode(second[1] as ArrayBuffer)).toBe('⚽');
    expect(host.mock.calls[3]).toEqual(['finish_native_export', { id: '1' }]);
  });

  it('treats cancellation as a no-op and does not fall back to browser download', async () => {
    host.mockResolvedValueOnce(null);
    expect(await downloadContent('data', 'text/csv', 'report.csv')).toBe('cancelled');
    expect(host.mock.calls).toEqual([['begin_native_export', { filename: 'report.csv', size: 4 }]]);
  });

  it('aborts a partial transfer if the view becomes stale during the dialog', async () => {
    let current = true;
    host.mockImplementationOnce(async () => { current = false; return '2'; });
    expect(await downloadContent('data', 'text/csv', 'report.csv', () => current)).toBe('cancelled');
    expect(host.mock.calls).toEqual([
      ['begin_native_export', { filename: 'report.csv', size: 4 }], ['abort_native_export', { id: '2' }]
    ]);
  });

  it('fails closed on wrong byte acknowledgement and aborts the stage', async () => {
    host.mockResolvedValueOnce('3').mockResolvedValueOnce(1);
    await expect(downloadContent('data', 'text/csv', 'report.csv')).rejects.toThrow('Invalid export receipt');
    expect(host.mock.calls.at(-1)).toEqual(['abort_native_export', { id: '3' }]);
    expect(host.mock.calls.some(call => call[0] === 'finish_native_export')).toBe(false);
  });

  it('rejects an unsuccessful publish without claiming success or retrying', async () => {
    host.mockResolvedValueOnce('4').mockResolvedValueOnce(4).mockRejectedValueOnce('storage_conflict');
    await expect(downloadContent('data', 'text/csv', 'report.csv')).rejects.toBe('storage_conflict');
    expect(host.mock.calls.at(-1)).toEqual(['abort_native_export', { id: '4' }]);
    expect(exportErrorMessage('storage_conflict', 'fallback')).toBe('Choose a new filename. Existing files are never replaced.');
  });

  it('prevents parallel dialogs and releases its lease on cancellation', async () => {
    let cancel: ((value: null) => void) | undefined;
    host.mockImplementationOnce(() => new Promise(resolve => { cancel = resolve; }));
    const pending = downloadContent('data', 'text/csv', 'report.csv');
    await expect(downloadContent('data', 'text/csv', 'other.csv')).rejects.toThrow('already active');
    cancel!(null);
    expect(await pending).toBe('cancelled');
    host.mockResolvedValueOnce(null);
    expect(await downloadContent('data', 'text/csv', 'other.csv')).toBe('cancelled');
  });
});
