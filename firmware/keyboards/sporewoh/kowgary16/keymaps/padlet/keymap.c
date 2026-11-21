/*
Copyright 2022 sporewoh

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 2 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program.  If not, see <http://www.gnu.org/licenses/>.
*/

#include QMK_KEYBOARD_H

#include <string.h>

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
  [0] = LAYOUT_ortho_4x10(
    KC_7,      KC_8,    KC_9,  KC_BACKSLASH,
    KC_4,      KC_5,    KC_6,  LSFT(KC_8),
    KC_1,      KC_2,    KC_3,  KC_MINUS,
    KC_0,      KC_DOT,  KC_ENTER, LSFT(KC_EQUAL)
  )
};

#if defined(ENCODER_MAP_ENABLE)
const uint16_t PROGMEM encoder_map[][NUM_ENCODERS][2] = {
    [0] =   { ENCODER_CCW_CW(KC_VOLD, KC_VOLU) },
};
#endif

/* Padlet layer-state query.
 *
 * Request:  raw HID report, data[0]=0x70 data[1]=0x50 data[2]=0x01.
 * Response: data[3] = protocol version (1)
 *           data[4..7]  = layer_state, little endian
 *           data[8..11] = default_layer_state, little endian
 * Anything else falls through with data[0] = 0xFF (id_unhandled).
 *
 * via.c dispatches unknown command ids here and sends the same buffer back
 * afterwards; do not call raw_hid_send() from this function.
 */
void raw_hid_receive_kb(uint8_t *data, uint8_t length) {
    if (length >= 12 && data[0] == 0x70 && data[1] == 0x50 && data[2] == 0x01) {
        uint32_t ls = (uint32_t)layer_state;
        uint32_t dl = (uint32_t)default_layer_state;
        data[3] = 1;
        memcpy(&data[4], &ls, 4);
        memcpy(&data[8], &dl, 4);
        return;
    }
    data[0] = 0xFF;
}
