export default {
    idl: 'target/codama-idl/interface.json',
    before: [],
    scripts: {
        idl: { from: '@codama/renderers-core#writeIdlVisitor', args: ['idl.json'] },
        rust: {
            from: '@codama/renderers-rust',
            args: [
                'clients/rust',
                {
                    crateFolder: 'clients/rust',
                    formatCode: false,
                    anchorTraits: false,
                    dependencyVersions: { thiserror: '^2.0.20' },
                },
            ],
        },
        js: {
            from: '@codama/renderers-js',
            args: [
                'clients/js',
                {
                    kitImportStrategy: 'rootOnly',
                    syncPackageJson: true,
                    prettierOptions: {
                        arrowParens: 'avoid',
                        printWidth: 120,
                        singleQuote: true,
                        tabWidth: 4,
                        trailingComma: 'all',
                    },
                },
            ],
        },
    },
};
