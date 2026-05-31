import { useState, useEffect } from "react";
import { DEFAULT_CONFIG, TIER_FEATURES, type AppConfig, type SubscriptionTier } from "../config";

/**
 * Returns the current app config (feature flags + subscription tier).
 *
 * EXTENSION POINT: When the server subscription system is ready, replace the
 * body of this hook with an API call:
 *
 *   const res = await fetch("https://api.aryber.com/v1/subscription", {
 *     headers: { Authorization: `Bearer ${token}` },
 *   });
 *   const { tier } = await res.json();
 *   return { tier, features: TIER_FEATURES[tier] };
 *
 * Until then, all users get the "free" config from DEFAULT_CONFIG.
 */
export function useAppConfig(): AppConfig {
  const [config] = useState<AppConfig>(() => {
    const localTier = (localStorage.getItem("aryber_tier") ?? "free") as SubscriptionTier;
    if (localTier !== DEFAULT_CONFIG.tier) {
      return { tier: localTier, features: TIER_FEATURES[localTier] ?? DEFAULT_CONFIG.features };
    }
    return DEFAULT_CONFIG;
  });

  useEffect(() => {
    // NOTE: replace with server fetch when subscription is live.
  }, []);

  return config;
}
