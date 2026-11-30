// Re-encodes a four-component JPEG as YCCK (Adobe APP14 transform 2),
// keeping its stored CMYK values (tests/fixtures/pdf/images/PROVENANCE.md).
//
//   clang tools/pdf/ycck.c -I"$(brew --prefix jpeg-turbo)/include" \
//     -L"$(brew --prefix jpeg-turbo)/lib" -ljpeg -o ycck
//   ./ycck IN.jpg OUT.jpg

#include <stdio.h>
#include <stdlib.h>
#include <jpeglib.h>

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: ycck IN.jpg OUT.jpg\n");
        return 2;
    }
    FILE *in = fopen(argv[1], "rb");
    FILE *out = fopen(argv[2], "wb");
    if (!in || !out) {
        perror("ycck");
        return 1;
    }
    struct jpeg_error_mgr errors;
    struct jpeg_decompress_struct source;
    source.err = jpeg_std_error(&errors);
    jpeg_create_decompress(&source);
    jpeg_stdio_src(&source, in);
    jpeg_read_header(&source, TRUE);
    if (source.num_components != 4) {
        fprintf(stderr, "ycck: %s has %d components, not 4\n", argv[1], source.num_components);
        return 1;
    }
    source.out_color_space = JCS_CMYK;
    jpeg_start_decompress(&source);

    struct jpeg_compress_struct target;
    target.err = jpeg_std_error(&errors);
    jpeg_create_compress(&target);
    jpeg_stdio_dest(&target, out);
    target.image_width = source.output_width;
    target.image_height = source.output_height;
    target.input_components = 4;
    target.in_color_space = JCS_CMYK;
    jpeg_set_defaults(&target);
    jpeg_set_colorspace(&target, JCS_YCCK);
    jpeg_set_quality(&target, 90, TRUE);
    jpeg_start_compress(&target, TRUE);

    JSAMPROW row = malloc((size_t)source.output_width * 4);
    while (source.output_scanline < source.output_height) {
        jpeg_read_scanlines(&source, &row, 1);
        jpeg_write_scanlines(&target, &row, 1);
    }
    jpeg_finish_compress(&target);
    jpeg_finish_decompress(&source);
    free(row);
    fclose(out);
    fclose(in);
    return 0;
}
