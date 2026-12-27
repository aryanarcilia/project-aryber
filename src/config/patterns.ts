import { Boxes, Braces, Database, FileClock, Package } from "lucide-react";

export const groups = [
  { name: "Build outputs", Icon: Boxes, patterns: ["build", "dist", ".next", ".nuxt", "target", ".build", "*.xcarchive"] },
  { name: "Dependencies", Icon: Package, patterns: ["node_modules", "vendor", "Pods"] },
  { name: "Caches", Icon: Database, patterns: [".cache", ".gradle", "__pycache__", ".pytest_cache", ".parcel-cache"] },
  { name: "IDE & tooling", Icon: Braces, patterns: [".idea", ".dart_tool", ".flutter-plugins", ".flutter-plugins-dependencies"] },
  { name: "Temporary files", Icon: FileClock, patterns: [".DS_Store", "*.log", "*.tmp"] },
];

export const defaultPatterns = groups.flatMap(group => group.patterns);

