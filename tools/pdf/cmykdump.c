#include <stdio.h>
#include <jpeglib.h>
int main(int c, char **v) {
  struct jpeg_decompress_struct d; struct jpeg_error_mgr e;
  FILE *f = fopen(v[1], "rb"); d.err = jpeg_std_error(&e); jpeg_create_decompress(&d);
  jpeg_stdio_src(&d, f); jpeg_read_header(&d, TRUE); d.out_color_space = JCS_CMYK; d.do_fancy_upsampling = FALSE;
  jpeg_start_decompress(&d); unsigned char row[4096]; JSAMPROW r = row;
  while (d.output_scanline < d.output_height) { jpeg_read_scanlines(&d, &r, 1); fwrite(row, 1, d.output_width * 4, stdout); }
  jpeg_finish_decompress(&d); return 0;
}
