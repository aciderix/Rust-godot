# Oracle-only module for the Godot -> Rust port (never part of the engine itself).
# Built with: scons ... tests=yes custom_modules=port/oracle/cpp_modules


def can_build(env, platform):
    return env["tests"]


def configure(env):
    pass
