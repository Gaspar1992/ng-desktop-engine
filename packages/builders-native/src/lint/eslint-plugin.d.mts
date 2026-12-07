export interface NativeEslintConfigOptions {
  tsFiles?: string[];
  htmlFiles?: string[];
}

export interface NgDesktopEslintPlugin {
  meta: {
    name: string;
    version: string;
  };
  rules: {
    'no-unsupported-html-tag': Record<string, unknown>;
    'no-unsupported-html-attr': Record<string, unknown>;
    'no-browser-only-globals': Record<string, unknown>;
  };
  configs: {
    recommended: Array<Record<string, unknown>>;
  };
}

export declare const ngDesktopEslintPlugin: NgDesktopEslintPlugin;

export declare function createNativeEslintConfig(
  options?: NativeEslintConfigOptions,
): Array<Record<string, unknown>>;

export default ngDesktopEslintPlugin;
