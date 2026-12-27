export type Scope = { only: boolean; includes: string[]; excludes: string[] };
export const allFolders: Scope = { only: false, includes: [], excludes: [] };

// Older macOS WebViews may lack crypto.randomUUID on a custom URL scheme.
export const jobId = () => crypto.getRandomValues(new Uint32Array(4)).join("-");
