export default {
    idl: 'target/codama-idl/interface.json',
    before: [{ from: './scripts/event-discriminators.mjs' }],
    scripts: {
        idl: { from: '@codama/renderers-core#writeIdlVisitor', args: ['idl.json'] },
        rust: [{
            // Rust re-exports interface::events instead of generating duplicate event types.
            from: 'codama#deleteNodesVisitor',
            args: [['[eventNode]', '[definedTypeNode]eventContext']],
        }, {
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
        }],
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
