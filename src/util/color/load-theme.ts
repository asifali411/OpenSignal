import { theme } from "@/const/theme";

const camelToKebab = (str: string): string => {
  return str.replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase();
};

const loadTheme = () => {
  Object.entries(theme).forEach(([colorName, rgbValue]) => {
    document.documentElement.style.setProperty(
      `--color-${camelToKebab(colorName)}`,
      `rgb(${rgbValue[0]}, ${rgbValue[1]}, ${rgbValue[2]})`,
    );
  });
};

export default loadTheme;
