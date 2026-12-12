// Standalone C++ oracle for core/os/time_enums: enumerator values, underlying types (size,
// signedness) and the default hash of the enums.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/time_enums

#include "port_oracle_sa.h"

#include "core/os/time_enums.h"
#include "core/templates/hashfuncs.h"

#include <type_traits>

using namespace PortOracleSA;

template <typename E>
static Val enum_info(std::initializer_list<E> p_values) {
	std::vector<Val> v;
	for (E e : p_values) {
		v.push_back(enc_list({ enc_int((int64_t)e), enc_uint(HashMapHasherDefault::hash(e)) }));
	}
	using U = std::underlying_type_t<E>;
	return enc_list({ enc_list(v), enc_int(sizeof(U)), enc_bool(std::is_signed_v<U>) });
}

int main() {
	write("core/os/time_enums", "month", enum_info({ MONTH_JANUARY, MONTH_FEBRUARY, MONTH_MARCH, MONTH_APRIL, MONTH_MAY, MONTH_JUNE, MONTH_JULY, MONTH_AUGUST, MONTH_SEPTEMBER, MONTH_OCTOBER, MONTH_NOVEMBER, MONTH_DECEMBER }));
	write("core/os/time_enums", "weekday", enum_info({ WEEKDAY_SUNDAY, WEEKDAY_MONDAY, WEEKDAY_TUESDAY, WEEKDAY_WEDNESDAY, WEEKDAY_THURSDAY, WEEKDAY_FRIDAY, WEEKDAY_SATURDAY }));
	return 0;
}
