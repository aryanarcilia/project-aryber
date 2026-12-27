// ─── Subscription tiers ───────────────────────────────────────────────────
// Add tiers here as the server subscription system is introduced.
export type SubscriptionTier = "free" | "pro" | "team";

// ─── Feature definitions ──────────────────────────────────────────────────
// Each feature can be gated by tier. When a server subscription check is
// added, replace DEFAULT_CONFIG with the server response mapped to this shape.
export interface FeatureFlags {
  /** Max files that can be loaded at once. */
  maxFilesPerBatch: number;

  /** Whether batch-remove across all files is available. */
  batchRemoveAll: boolean;

  // Future gates (not yet implemented):
  // cloudSync: boolean;
  // exportReport: boolean;
  // scheduledScan: boolean;
}

export interface AppConfig {
  tier: SubscriptionTier;
  features: FeatureFlags;
}

// ─── Per-tier limits ──────────────────────────────────────────────────────
// Update this map when subscription tiers are live.
export const TIER_FEATURES: Record<SubscriptionTier, FeatureFlags> = {
  free: {
    maxFilesPerBatch: 10,
    batchRemoveAll: false,
  },
  pro: {
    maxFilesPerBatch: 50,
    batchRemoveAll: true,
  },
  team: {
    maxFilesPerBatch: 200,
    batchRemoveAll: true,
  },
};

// ─── Default (local, no server) ───────────────────────────────────────────
export const DEFAULT_CONFIG: AppConfig = {
  tier: "free",
  features: TIER_FEATURES["free"],
};

// ─── External links ───────────────────────────────────────────────────────
/**
 * Where "Check SynthID" sends the user. The app never uploads anything itself:
 * it opens this page in the default browser and reveals the file in Finder so
 * the user can upload it manually. Google's public detector portal domain was
 * not confirmed from a primary source, so this points at the official SynthID
 * page, which links to the current ways to check (portal, Gemini app).
 */
export const SYNTHID_CHECK_URL = "https://deepmind.google/synthid";
