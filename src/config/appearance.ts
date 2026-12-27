import { theme, type ThemeConfig } from "antd";

export type ColorMode = "dark" | "light";
export type Appearance = ColorMode | "system";

// Shared by the window, Ant Design and dialogs rendered outside the app shell.
export const palettes = {
  dark: {
    canvas: "#0c1019", panel: "#181e2a", elevated: "#222b3a", control: "#252e3e",
    ink: "#f6f8fc", secondary: "#c0cada", muted: "#a6b3c8", disabled: "#8390a5",
    line: "#30394a", border: "#46546b", accent: "#ff9b50", selected: "#402a20",
    active: "#e45b0b", inactive: "#68758a", success: "#59d6a3", danger: "#ff8792",
  },
  light: {
    canvas: "#eef2f7", panel: "#ffffff", elevated: "#ffffff", control: "#f3f6fa",
    ink: "#182237", secondary: "#44536b", muted: "#596980", disabled: "#8590a2",
    line: "#e1e6ed", border: "#c4cedc", accent: "#ac4005", selected: "#ffede0",
    active: "#cd4c06", inactive: "#748197", success: "#107550", danger: "#b42337",
  },
};

export function antTheme(mode: ColorMode): ThemeConfig {
  const colors = palettes[mode];
  const dark = mode === "dark";
  return {
    algorithm: dark ? theme.darkAlgorithm : theme.defaultAlgorithm,
    token: {
      colorBgBase: colors.canvas,
      colorBgContainer: colors.panel,
      colorBgElevated: colors.elevated,
      colorText: colors.ink,
      colorTextSecondary: colors.secondary,
      colorTextTertiary: colors.muted,
      colorTextDisabled: colors.disabled,
      colorBorder: colors.border,
      colorBorderSecondary: colors.line,
      colorPrimary: colors.active,
      colorPrimaryBg: colors.selected,
      colorLink: colors.accent,
      colorError: colors.danger,
      colorSuccess: colors.success,
      borderRadius: 9,
      controlHeight: 36,
      fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
    },
    components: {
      Switch: {
        colorPrimary: colors.active, colorPrimaryHover: "#d85006",
        colorTextQuaternary: colors.inactive, colorTextTertiary: colors.inactive,
      },
      Checkbox: { colorBorder: colors.inactive, colorPrimary: colors.active },
      Radio: { colorBorder: colors.inactive, colorPrimary: colors.active },
      Button: {
        primaryShadow: "none", defaultShadow: "none", defaultBg: colors.control,
        defaultHoverColor: colors.accent, defaultHoverBorderColor: colors.accent,
        colorError: "#c52339", colorErrorHover: "#a8182d",
      },
      Segmented: { trackBg: colors.control, itemSelectedBg: colors.panel, itemSelectedColor: colors.accent },
      Select: { optionSelectedBg: colors.selected },
      Progress: { defaultColor: colors.active },
      Tooltip: { colorBgSpotlight: "#253147" },
    },
  };
}
