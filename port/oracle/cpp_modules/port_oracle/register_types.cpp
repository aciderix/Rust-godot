#include "register_types.h"

// The oracle module registers nothing: it only contributes doctest cases
// (tests/*.h) that dump goldens for engine internals not reachable from scripts.
void initialize_port_oracle_module(ModuleInitializationLevel p_level) {}
void uninitialize_port_oracle_module(ModuleInitializationLevel p_level) {}
