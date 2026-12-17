import { execFileSync } from 'node:child_process';
import { realpathSync, statSync } from 'node:fs';
import { win32 } from 'node:path';

const hostVariable = 'MANAGERHUB_SMOKE_POWERSHELL';
const scopes = ['MachinePolicy', 'UserPolicy', 'Process', 'CurrentUser', 'LocalMachine'];
const policies = ['Undefined', 'Restricted', 'AllSigned', 'RemoteSigned', 'Unrestricted', 'Bypass', 'Default'];
const samePath = (left, right) => win32.normalize(left).toLowerCase() === win32.normalize(right).toLowerCase();

export function smokeHostPath(env) {
  const configured = env[hostVariable];
  const path = configured ?? (env.SystemRoot && win32.join(env.SystemRoot, 'System32/WindowsPowerShell/v1.0/powershell.exe'));
  if (typeof path !== 'string' || !/^[a-z]:[\\/]/iu.test(path) || win32.extname(path).toLowerCase() !== '.exe') {
    throw new Error('BLOCKED: ' + hostVariable + ' must name an absolute local Windows .exe path.');
  }
  return win32.normalize(path);
}

export function smokeHostEnvironment(env) {
  // A module path composed by one edition can hide the selected edition's
  // own modules. Let that host construct its normal defaults from scratch.
  return Object.fromEntries(Object.entries(env).filter(([key]) => key.toLowerCase() !== 'psmodulepath'));
}

export function validateSmokeHost(report, executablePath) {
  const version = /^(\d+)\.(\d+)\.\d+(?:\.\d+)?$/u.exec(report?.version);
  if (typeof report?.executablePath !== 'string' || !samePath(report.executablePath, executablePath) ||
      !version || !((report.edition === 'Desktop' && version[1] === '5' && version[2] === '1') ||
        (report.edition === 'Core' && version[1] === '7' && Number(version[2]) >= 4))) {
    throw new Error('BLOCKED: smoke requires the selected Windows PowerShell 5.1 or stable PowerShell 7.4+ (7.x) executable.');
  }
  if (!['AllSigned', 'RemoteSigned', 'Unrestricted'].includes(report.executionPolicy) ||
      !scopes.every(scope => policies.includes(report.executionPolicyScopes?.[scope]))) {
    throw new Error('BLOCKED: smoke requires a permitted script execution policy and complete scope evidence.');
  }
  return report;
}

export function prepareSmokeHost(script, cwd, env = process.env) {
  const configured = smokeHostPath(env);
  let executablePath;
  try {
    executablePath = realpathSync.native(configured);
    if (!statSync(executablePath).isFile()) throw new Error('Path is not a file.');
  } catch (error) {
    throw new Error('BLOCKED: selected smoke PowerShell executable is unavailable: ' + configured, { cause: error });
  }
  const options = {
    cwd, env: smokeHostEnvironment(env), encoding: 'utf8', windowsHide: true, maxBuffer: 32 * 1024 * 1024,
  };
  const invoke = args => execFileSync(executablePath,
    ['-NoLogo', '-NoProfile', '-NonInteractive', '-STA', '-File', script, ...args], options).trim();
  let report;
  try {
    report = JSON.parse(invoke(['-HostPreflight']));
  } catch (error) {
    throw new Error('BLOCKED: selected smoke PowerShell failed preflight: ' + executablePath + '\n' + error.message, { cause: error });
  }
  const receipt = validateSmokeHost(report, executablePath);
  return {
    receipt,
    run(directory, installed = false) {
      return invoke(['-ReleaseDirectory', directory, ...(installed ? ['-Installed'] : [])]);
    },
  };
}
