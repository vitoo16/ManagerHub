import { expect, type Page } from '@playwright/test';

type ExportedFile = { filename: string; text: string };
export type NativeExportWindow = Window & {
  __mhNativeExport: (command: string, args: unknown, options: unknown) => unknown;
  __mhExported: ExportedFile[];
  __mhExportOutcome: 'save' | 'cancel' | 'conflict';
};

/** Renderer-boundary mock only. The actual add-only filesystem transaction is covered in Rust. */
export async function installNativeExportMock(page: Page) {
  await page.addInitScript(() => {
    const host = window as unknown as NativeExportWindow;
    host.__mhExported = [];
    host.__mhExportOutcome = 'save';
    let next = 0;
    let staged: { id: string; filename: string; data: Uint8Array; offset: number } | null = null;
    host.__mhNativeExport = (command, args, options) => {
      const dto = args as { filename: string; size: number; id: string };
      switch (command) {
        case 'begin_native_export': {
          if (staged || !/\.(csv|json)$/iu.test(dto.filename)) throw 'invalid_query';
          if (host.__mhExportOutcome === 'cancel') return null;
          if (host.__mhExportOutcome === 'conflict') throw 'storage_conflict';
          const id = String(++next);
          staged = { id, filename: dto.filename, data: new Uint8Array(dto.size), offset: 0 };
          return id;
        }
        case 'append_native_export': {
          const headers = (options as { headers: Record<string, string> }).headers;
          if (!staged || headers['x-managerhub-export-id'] !== staged.id || !(args instanceof ArrayBuffer)) throw 'invalid_query';
          const chunk = new Uint8Array(args);
          if (!chunk.length || chunk.length > 1024 * 1024 || staged.offset + chunk.length > staged.data.length) throw 'storage_limit';
          staged.data.set(chunk, staged.offset);
          staged.offset += chunk.length;
          return staged.offset;
        }
        case 'finish_native_export': {
          if (!staged || staged.id !== dto.id || staged.offset !== staged.data.length) throw 'invalid_query';
          host.__mhExported.push({ filename: staged.filename, text: new TextDecoder('utf-8', { ignoreBOM: true }).decode(staged.data) });
          const size = staged.offset;
          staged = null;
          return size;
        }
        case 'abort_native_export':
          if (staged?.id === dto.id) staged = null;
          return;
        default: throw new Error('Unexpected export command: ' + command);
      }
    };
  });
}

export async function nativeExport(page: Page, action: () => Promise<void>): Promise<ExportedFile> {
  const read = () => page.evaluate(() => (window as unknown as NativeExportWindow).__mhExported);
  const before = (await read()).length;
  const downloads: string[] = [];
  const onDownload = (download: { suggestedFilename(): string }) => downloads.push(download.suggestedFilename());
  page.on('download', onDownload);
  try {
    await action();
    await expect.poll(async () => (await read()).length).toBe(before + 1);
    expect(downloads).toEqual([]);
    return (await read())[before]!;
  } finally { page.off('download', onDownload); }
}
