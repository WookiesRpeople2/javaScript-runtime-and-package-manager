# Simple JavaScript runtime and package manager

this is a simple javaScript runtime and package manager

# Commands
```bash
adv init <name-of-project>
```

```bash
adv run <name-of-file>.js/.cjs/.mjs/.ts
```

```bash
adv install <name of package> <version>
```

```bash
adv uninstall <name-of-package>
```

not working correctly:
```bash
adv exec <name-of-package>
```

# Features
- [x] runs in esm
- [x] runs in common js
- [x] runs in typescript
- [x] install packages
- [x] cahches packages(for the moment the local cache is the global cache)

# Changes for the feature
- [] more optimized install system to make the package manager even faster
- [] add support for exec of node modules, not working correctly right now
- [] add more advanced common js handling
- [] add more node apis
- [] remove all dependencies from node(processes(node version)), this will indeed mean hosting my own package repository

# Available node_apis
- [x] child-processes
- [x] console
- [x] dns
- [x] fetch
- [x] fileSystem
- [x] https
- [x] os
- [x] path
- [x] processes
- [x] stream
- [x] url
- [x] util
