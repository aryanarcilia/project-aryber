import { Tag } from "antd";

const CATEGORY_COLORS: Record<string, string> = {
  "EXIF/0": "blue",
  "EXIF/1": "geekblue",
  "EXIF/2": "orange",
  "EXIF/3": "volcano",
  Segment: "default",
  C2PA: "cyan",
  XMP: "orange",
  "AI Watermark": "red",
  "PDF Info": "gold",
  File: "default",
  Video: "cyan",
  Track: "cyan",
  Tags: "green",
  "Core Properties": "processing",
  "App Properties": "blue",
};

interface Props {
  category: string;
}

export function CategoryBadge({ category }: Props) {
  const color = CATEGORY_COLORS[category] ?? "default";
  return (
    <Tag color={color} style={{ margin: 0 }}>
      {category}
    </Tag>
  );
}
