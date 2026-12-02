import { useCallback, useEffect, useRef, useState } from 'react';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from './download-content';

/** Keep report controls responsive while the native save dialog/transfer is active. */
export function useReportExport(fallback: string, scope?: unknown) {
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);
  const active = useRef(true);
  const pending = useRef(false);
  const latestScope = useRef(scope);
  latestScope.current = scope;
  useEffect(() => { active.current = true; return () => { active.current = false; }; }, []);
  const exportReport = useCallback(async (create: () => string, filename: string) => {
    if (pending.current || !active.current) return false;
    const isCurrent = () => active.current && latestScope.current === scope;
    pending.current = true;
    setExporting(true);
    setExportError(null);
    setExportNotice(null);
    try {
      const outcome = await downloadContent(create(), 'text/csv;charset=utf-8', filename, isCurrent);
      if (isCurrent() && outcome === 'saved') setExportNotice(NATIVE_EXPORT_SAVED);
      return outcome !== 'cancelled';
    } catch (error) {
      if (isCurrent()) setExportError(exportErrorMessage(error, fallback));
      return false;
    } finally {
      pending.current = false;
      if (active.current) setExporting(false);
    }
  }, [fallback, scope]);
  return { exporting, exportError, exportNotice, exportReport };
}
