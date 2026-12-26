import { isSweepError, type SweepError } from "@sweep/contracts";
import { t } from "../i18n";

export function formatError(err: unknown): string {
  if (isSweepError(err)) {
    return formatSweepError(err);
  }
  if (err instanceof Error) return err.message;
  return String(err);
}

export function formatSweepError(err: SweepError): string {
  const base = t(`errors.${err.code}`);
  if (err.detail) {
    return `${base} (${err.detail})`;
  }
  return base;
}
