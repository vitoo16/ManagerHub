import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { lstat, realpath } from 'node:fs/promises';
import { basename, dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { createServer } from 'vite';
import { publishVerifiedCopy } from './fm2013-ca-copy-publication.mjs';
import { readBoundedRegularFile, readBoundedUtf8File } from './local-research-files.mjs';

const options = {
  source: { type: 'string' },
  executable: { type: 'string' },
  receipt: { type: 'string' },
  trace: { type: 'string' },
  player: { type: 'string', multiple: true },
  ca: { type: 'string', multiple: true },
  output: { type: 'string' },
  confirm: { type: 'string' },
  plan: { type: 'string' }
};
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
async function hashRegularFile(path) {
  if (!(await lstat(path)).isFile()) throw new Error('Hash input must be a regular file.');
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest('hex');
}

export async function runWriterCertification(args, mode) {
  if (mode !== 'ca' && mode !== 'fields') throw new Error('Unknown certification command.');
  const { values } = parseArgs({ args, options });
  for (const key of ['source', 'executable', 'receipt', 'trace', 'output', ...(mode === 'ca' ? ['player', 'ca'] : ['plan'])]) {
    if (!values[key]) throw new Error(`Missing --${key}`);
  }
  if ((mode === 'ca' && values.plan) || (mode === 'fields' && (values.player || values.ca))) {
    throw new Error('Use only the arguments for the selected certification command.');
  }
  const sourcePath = resolve(values.source);
  const requestedOutput = resolve(values.output);
  const uids = (values.player ?? []).map(Number);
  const requestedCa = (values.ca ?? []).map(Number);
  if ((mode === 'ca' && (uids.length > 4 || uids.length !== requestedCa.length || new Set(uids).size !== uids.length ||
      values.player.some((uid, i) => !/^\d+$/u.test(uid) || !Number.isSafeInteger(uids[i]) || uids[i] < 1) ||
      values.ca.some((ca, i) => !/^\d+$/u.test(ca) || requestedCa[i] < 1 || requestedCa[i] > 200))) ||
      !requestedOutput.toLowerCase().endsWith('.fm') || basename(requestedOutput).includes(':')) {
    throw new Error('Select valid certification targets and a fresh .fm destination.');
  }

  const receiptPath = resolve(values.receipt);
  if (process.platform !== 'win32' || !process.env.LOCALAPPDATA) {
    throw new Error('Writer certification requires the local Windows evidence store.');
  }
  const evidenceDirectory = await realpath(join(process.env.LOCALAPPDATA, 'ManagerHub', 'WriterCertification'));
  const approvalPath = join(evidenceDirectory, 'reviewed-source.json');
  const outputPath = join(await realpath(dirname(requestedOutput)), basename(requestedOutput));
  const [{ bytes: receiptBytes, text: receiptText }, source, executable, approvedFile] = await Promise.all([
    readBoundedUtf8File(receiptPath, 64 * 1024),
    readBoundedRegularFile(sourcePath, 256 * 1024 * 1024),
    readBoundedRegularFile(values.executable, 128 * 1024 * 1024),
    readBoundedUtf8File(approvalPath, 8 * 1024)
  ]);
  const receipt = JSON.parse(receiptText);
  const sourceSha256 = sha256(source);
  const review = mode === 'fields' ? JSON.parse((await readBoundedUtf8File(values.plan, 64 * 1024)).text) : null;
  if (mode === 'fields' && (review?.schema !== 1 || Object.keys(review).length !== 3 ||
      review.sourceSha256 !== sourceSha256 || !Array.isArray(review.targets))) {
    throw new Error('Field plan requires schema 1, the exact source SHA-256 and reviewed targets.');
  }
  const receiptSha256 = sha256(receiptBytes);
  const backupPath = join(evidenceDirectory, `source-${sourceSha256}.fm`);
  const approval = JSON.parse(approvedFile.text);
  if (approval?.schema !== 1 || approval.sourceSha256 !== sourceSha256 ||
      approval.receiptSha256 !== receiptSha256 || approval.traceSha256 !== receipt?.traceSha256) {
    throw new Error('The source and receipt are outside the independently reviewed local enrollment.');
  }
  if (receipt?.provider !== 'Windows Kernel/FileIO' ||
      receipt.writerDirectRecorded !== true || receipt.allRequestOffsetsCoverSave !== true ||
      receipt.eventLoss !== 0 || !Number.isSafeInteger(receipt.matchedSuccessfulCompletions) ||
      receipt.matchedSuccessfulCompletions <= 0 || receipt.exeVersion !== '13.3.3f359652' ||
      receipt.storedVersion !== '13.3.3' || receipt.gameDbVersion !== '0x774' ||
      receipt.gameDbHmac !== 'verified_hmac_sha512' || receipt.bytes !== source.byteLength ||
      receipt.sourceSha256 !== sourceSha256 || receipt.exeSha256 !== sha256(executable) ||
      receipt.traceSha256 !== await hashRegularFile(values.trace)) {
    throw new Error('Source, executable or ETW trace does not match the reviewed provenance receipt.');
  }

  if (outputPath.toLowerCase() === backupPath.toLowerCase()) {
    throw new Error('Output must differ from the private backup path.');
  }
  try {
    await lstat(outputPath);
    throw new Error('The output path already exists. Select a new .fm destination.');
  } catch (err) {
    if (err?.code !== 'ENOENT') throw err;
  }

  const server = await createServer({ configFile: false, server: { middlewareMode: true, watch: null, ws: false }, appType: 'custom' });
  try {
    const { decodeFm2013Save } = await server.ssrLoadModule('/packages/domain/src/fm2013-offline/index.ts');
    const { deriveVerifiedFm2013SigningKey, writeFm2013CaCertificationCopy, writeFm2013FieldCertificationCopy } =
      await server.ssrLoadModule('/packages/domain/src/fm2013-offline/writer.ts');
    const { prepareFieldCertificationPlan } = await server.ssrLoadModule('/packages/domain/src/fm2013-offline/field-certification.ts');
    const key = await deriveVerifiedFm2013SigningKey(executable);
    try {
      const beforeDb = await decodeFm2013Save(new Uint8Array(source), { signingKey: key });
      if (beforeDb.source.build !== receipt.storedVersion ||
          beforeDb.source.gameDbVersionHex !== receipt.gameDbVersion ||
          beforeDb.source.checksumStatus !== 'verified_hmac_sha512') {
        throw new Error('The decoded baseline does not match the reviewed build, layout and checksum.');
      }
      const targets = mode === 'ca' ? uids.map((uid, i) => {
        const player = beforeDb.players.find(record => record.uid === uid);
        if (!player || player.actualCa < 1 || player.actualCa > 200) {
          throw new Error(`Player ${uid} is outside the reviewed CA scope.`);
        }
        return { entityKind: 'player', uid, field: 'actualCa', before: player.actualCa, after: requestedCa[i] };
      }) : review.targets;
      const { changes } = prepareFieldCertificationPlan(beforeDb, targets);
      const plan = {
        sourceSha256, receiptSha256, outputPath, backupPath,
        edits: mode === 'ca' ? changes.map(({ entityName, uid, before, after }) => {
          const player = beforeDb.players.find(record => record.uid === uid);
          return {
            name: entityName, uid, before, after,
            expectedUnchanged: { pa: player.potentialAbility, marketValueGbp: player.marketValueGbp }
          };
        }) : changes
      };
      const confirmation = sha256(JSON.stringify(plan));
      if (!values.confirm) {
        console.log(JSON.stringify({ preview: true, ...plan, confirmation }, null, 2));
      } else {
        if (values.confirm !== confirmation) throw new Error('Confirm the exact preview digest before publishing a copy.');
        async function verifyBackup(path) {
          const [original, backup] = await Promise.all([
            lstat(sourcePath, { bigint: true }),
            lstat(path, { bigint: true })
          ]);
          if (original.dev === backup.dev && original.ino === backup.ino) {
            throw new Error('Private backup must be a separate file from the source.');
          }
          if (await hashRegularFile(path) !== sourceSha256) throw new Error('Private backup SHA-256 differs from source.');
        }
        try { await publishVerifiedCopy(backupPath, source, verifyBackup); }
        catch (err) {
          if (err?.code !== 'EEXIST') throw err;
          await verifyBackup(backupPath);
        }

        const copyOptions = { reviewedSourceSha256: sourceSha256, outputFileName: basename(outputPath) };
        const result = mode === 'ca'
          ? await writeFm2013CaCertificationCopy(source, executable, {
            ...copyOptions, targets: plan.edits.map(({ uid, before, after }) => ({ uid, before, after }))
          })
          : await writeFm2013FieldCertificationCopy(source, executable, { ...copyOptions, targets });
        await publishVerifiedCopy(outputPath, result.bytes, async staged => {
          const reread = await readBoundedRegularFile(staged, 256 * 1024 * 1024);
          const afterDb = await decodeFm2013Save(new Uint8Array(reread), { signingKey: key });
          if (result.patchedFieldCount !== changes.length || sha256(reread) !== result.sha256 ||
              afterDb.source.sha256 !== result.sha256 || afterDb.source.checksumStatus !== 'verified_hmac_sha512' ||
              await hashRegularFile(sourcePath) !== sourceSha256) {
            throw new Error('Post-write field, source or staged copy checks failed.');
          }
        });

        console.log(JSON.stringify({ ...plan, outputSha256: result.sha256, certified: false }, null, 2));
      }
    } finally {
      key.fill(0);
    }
  } finally {
    await server.close();
  }
}
