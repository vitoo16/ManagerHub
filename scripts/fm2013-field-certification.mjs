import { runWriterCertification } from './fm2013-writer-certification.mjs';

await runWriterCertification(process.argv.slice(2), 'fields');
