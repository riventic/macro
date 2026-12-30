import { isTauri } from './platform';

export function getWebOrigin(): string {
  if (import.meta.env.VITE_RIVENTIC_ORIGIN)
    return import.meta.env.VITE_RIVENTIC_ORIGIN;
  if (isTauri()) {
    return import.meta.env.MODE === 'development'
      ? 'https://dev.macro.com'
      : 'https://macro.com';
  }
  return window.location.origin;
}
